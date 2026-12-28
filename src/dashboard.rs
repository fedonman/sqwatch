use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use color_eyre::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;

use crate::{
    backend::{
        Job, JobState,
        commands::{cancel_jobs, check_slurm_available, list_nodes, list_partitions, list_qos},
        query::{FIELD_SEP, QueryParams, UserFilter, fetch_jobs},
    },
    core::{
        config::{
            SavedSettings, load_columns, load_filters, load_layout, load_settings, save_columns,
            save_filters, save_layout, save_settings,
        },
        input::{InputConfig, InputLoop, Signal},
        job_detail::{JobDetailResolver, PendingLookup},
        job_fetcher::JobFetcher,
    },
    views::{
        chrome::{
            MIN_TABLE_WIDTH, build_frame, popup_rect, render_statusbar, render_titlebar,
            table_width,
        },
        custom_widget::CustomOutputWidget,
        fields::{FieldAction, FieldSelector, JobField, OrderedField, SortDirection},
        filter_tree::{FilterTree, FilterTreeAction},
        job_detail::JobDetailPopup,
        job_table::{CancelTargets, JobTable},
        output_widget::{OutputWidget, StreamKind},
        script_widget::ScriptWidget,
        theme::THEME,
        widget_selector::{VisibleWidgets, WidgetKind, WidgetSelector, WidgetSelectorAction},
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusWidget {
    Table,
    Script,
    Stdout,
    Stderr,
    Sidebar,
    Custom(usize),
}

pub struct Dashboard {
    pub alive: bool,
    pub input: InputLoop,
    pub table: JobTable,
    pub params: QueryParams,
    pub rt: Runtime,
    pub refreshed_at: Instant,
    pub field_sel: FieldSelector,
    pub stdout_widget: OutputWidget,
    pub stderr_widget: OutputWidget,
    pub script: ScriptWidget,
    pub filter_tree: FilterTree,
    pub widget_sel: WidgetSelector,
    pub visible_widgets: VisibleWidgets,
    use_default_panels: bool,
    split_width: u16,
    pub custom_widgets: Vec<CustomOutputWidget>,
    pub focus: FocusWidget,
    pub notice: String,
    pub notice_expires: Option<Instant>,
    pub refresh_secs: u64,
    pub known_partitions: Vec<String>,
    pub known_qos: Vec<String>,
    pub known_nodes: Vec<String>,
    pub known_states: Vec<JobState>,
    pub visible_fields: Vec<JobField>,
    pub sort_fields: Vec<OrderedField>,
    pub login_user: String,
    pending_cancel: CancelTargets,
    help: Option<HelpPopup>,
    detail_popup: Option<JobDetailPopup>,
    pending_lookup: Option<PendingLookup>,
    job_detail_resolver: JobDetailResolver,
    job_fetcher: JobFetcher,
    pending_filter_apply: bool,
}

impl Dashboard {
    pub fn new() -> Result<Self> {
        check_slurm_available()?;

        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime init failed");

        // A config file that is present but unreadable must not pass for a
        // first run: say so, and leave the file alone until the user saves.
        let mut config_errors = Vec::new();

        let login_user = std::env::var("USER").ok().filter(|s| !s.trim().is_empty());
        let mut params = QueryParams::default();
        match load_filters() {
            Ok(Some(saved)) => saved.apply_with_warnings(&mut params, &mut config_errors),
            Ok(None) => {
                params.user = login_user.as_deref().map(|name| {
                    // Login names such as "a.smith" must match only that account.
                    if matches!(UserFilter::parse(name), UserFilter::Regex(_)) {
                        format!("^{}$", regex::escape(name))
                    } else {
                        name.to_owned()
                    }
                });
            }
            Err(e) => config_errors.push(e),
        }

        // An empty sidebar section is a real answer on some clusters, so a
        // failed probe has to say so rather than blend in with one.
        let mut probe_errors = Vec::new();
        let known_partitions = Self::probe(
            "partitions",
            rt.block_on(list_partitions()),
            &mut probe_errors,
        );
        let known_qos = Self::probe("QoS", rt.block_on(list_qos()), &mut probe_errors);
        let known_nodes = Self::probe("nodes", rt.block_on(list_nodes()), &mut probe_errors);
        let known_states = JobState::all_known();

        let default_columns = || {
            (
                JobField::defaults(),
                vec![OrderedField {
                    field: JobField::Id,
                    direction: SortDirection::Asc,
                }],
            )
        };
        let (visible_fields, sort_fields) = match load_columns() {
            Ok((saved, unknown)) => {
                if !unknown.is_empty() {
                    config_errors.push(format!(
                        "Saved columns that no longer exist were left out: {}",
                        unknown.join(", ")
                    ));
                }
                saved.unwrap_or_else(default_columns)
            }
            Err(e) => {
                config_errors.push(e);
                default_columns()
            }
        };

        let refresh_secs = match load_settings() {
            Ok(saved) => saved.map(|s| s.refresh_secs.clamp(1, 60)).unwrap_or(3),
            Err(e) => {
                config_errors.push(e);
                3
            }
        };

        let saved_layout = match load_layout() {
            Ok(saved) => saved,
            Err(e) => {
                config_errors.push(e);
                None
            }
        };
        let use_default_panels = saved_layout.is_none();
        let visible_widgets = saved_layout.unwrap_or_default();
        let custom_widgets = visible_widgets
            .custom
            .iter()
            .enumerate()
            .map(|(i, def)| CustomOutputWidget::new(i, def.title.clone(), def.filename.clone()))
            .collect();

        let mut dashboard = Self {
            alive: true,
            input: InputLoop::start(InputConfig::default()),
            table: JobTable::new(),
            params,
            rt,
            refreshed_at: Instant::now(),
            field_sel: FieldSelector::new(visible_fields.clone(), sort_fields.clone()),
            stdout_widget: OutputWidget::new_for(StreamKind::Stdout),
            stderr_widget: OutputWidget::new_for(StreamKind::Stderr),
            script: ScriptWidget::new(),
            filter_tree: FilterTree::new(),
            widget_sel: WidgetSelector::new(),
            visible_widgets,
            use_default_panels,
            split_width: 0,
            custom_widgets,
            focus: FocusWidget::Table,
            notice: String::new(),
            notice_expires: None,
            refresh_secs,
            known_partitions,
            known_qos,
            known_nodes,
            known_states,
            visible_fields,
            sort_fields,
            login_user: login_user.unwrap_or_else(|| "unknown".into()),
            pending_cancel: CancelTargets::default(),
            help: None,
            detail_popup: None,
            pending_lookup: None,
            job_detail_resolver: JobDetailResolver::new(),
            job_fetcher: JobFetcher::new(),
            pending_filter_apply: false,
        };

        if dashboard.visible_widgets.filters {
            dashboard.filter_tree.sync_from_params(&dashboard.params);
        }

        // One flash for everything startup found wrong: a second call would
        // replace the first message rather than add to it.
        let startup_errors: Vec<String> = config_errors.into_iter().chain(probe_errors).collect();
        if !startup_errors.is_empty() {
            dashboard.flash(startup_errors.join("; "), 10);
        }

        dashboard.reload_jobs_sync();
        Ok(dashboard)
    }

    /// Keep a startup probe's list, or note why the sidebar section is empty.
    fn probe(label: &str, result: Result<Vec<String>>, errors: &mut Vec<String>) -> Vec<String> {
        match result {
            Ok(values) => values,
            Err(e) => {
                errors.push(format!("no {} ({})", label, e));
                Vec::new()
            }
        }
    }

    pub fn run<B: ratatui::backend::Backend>(
        &mut self,
        terminal: &mut ratatui::Terminal<B>,
    ) -> Result<()>
    where
        B::Error: Send + Sync + 'static,
    {
        while self.alive {
            terminal.draw(|f| self.draw(f))?;
            self.process_input()?;
        }

        Ok(())
    }

    /// Synchronous job reload, used only during initialization.
    fn reload_jobs_sync(&mut self) {
        self.rebuild_format();

        let jobs = match self.rt.block_on(fetch_jobs(&self.params)) {
            Ok(jobs) => jobs,
            Err(e) => {
                self.flash(format!("squeue failed: {}", e), 10);
                Vec::new()
            }
        };
        self.apply_fetched_jobs(jobs);
    }

    /// Submit an asynchronous job list reload to the background fetcher.
    fn submit_reload(&mut self) {
        self.rebuild_format();
        let p = self.params.clone();
        self.job_fetcher.submit(p);
    }

    /// Apply regex filters and update the table at startup and on refresh.
    fn apply_fetched_jobs(&mut self, mut jobs: Vec<Job>) {
        let total = jobs.len();
        let stats = self.run_regex_filters(&mut jobs);

        if self.pending_filter_apply {
            self.pending_filter_apply = false;
            let remaining = jobs.len();
            let desc = self.filter_summary();
            if !desc.is_empty() && desc != "No filters applied" {
                self.flash(
                    format!("Filters applied: {} ({} jobs shown)", desc, remaining),
                    3,
                );
            } else {
                self.flash(format!("Filters cleared ({} jobs shown)", remaining), 3);
            }
        } else if !stats.is_empty() && self.notice_expires.is_none_or(|t| t <= Instant::now()) {
            // Keep startup warnings and cancellation results visible until they expire.
            let remaining = jobs.len();
            let pct = if total > 0 {
                (remaining as f64 / total as f64) * 100.0
            } else {
                100.0
            };
            self.flash(
                format!(
                    "Filtered: {}/{} total ({:.1}%) [{}]",
                    remaining,
                    total,
                    pct,
                    stats.join(", ")
                ),
                5,
            );
        }

        self.table.set_jobs(jobs);
        self.refreshed_at = Instant::now();
    }

    fn apply_regex_filter(
        jobs: &mut Vec<crate::backend::Job>,
        pattern: &str,
        field: fn(&crate::backend::Job) -> &str,
    ) -> std::result::Result<Option<String>, regex::Error> {
        if pattern.is_empty() {
            return Ok(None);
        }
        let re = regex::Regex::new(pattern)?;
        let before = jobs.len();
        jobs.retain(|j| re.is_match(field(j)));
        let after = jobs.len();
        if before != after && before > 0 {
            Ok(Some(format!(
                "{}/{} ({:.1}%)",
                after,
                before,
                (after as f64 / before as f64) * 100.0
            )))
        } else {
            Ok(None)
        }
    }

    /// Apply local regex filters to `jobs`, returning a
    /// stat string per filter that removed rows. Shared by the synchronous
    /// startup reload and the async fetch path.
    fn run_regex_filters(&mut self, jobs: &mut Vec<Job>) -> Vec<String> {
        let mut stats = Vec::new();
        if let UserFilter::Regex(pat) = self.params.user_filter() {
            match Self::apply_regex_filter(jobs, pat, |j| &j.user) {
                Ok(Some(stat)) => stats.push(format!("user: {}", stat)),
                Ok(None) => {}
                Err(e) => self.flash(format!("Invalid user regex pattern: {}", e), 3),
            }
        }
        if let Some(pat) = self.params.name_pattern.as_deref() {
            match Self::apply_regex_filter(jobs, pat, |j| &j.name) {
                Ok(Some(stat)) => stats.push(format!("name: {}", stat)),
                Ok(None) => {}
                Err(e) => self.flash(format!("Invalid name regex pattern: {}", e), 3),
            }
        }
        if let Some(pat) = self.params.job_id_pattern.as_deref() {
            match Self::apply_regex_filter(jobs, pat, |j| &j.job_id) {
                Ok(Some(stat)) => stats.push(format!("job ID: {stat}")),
                Ok(None) => {}
                Err(e) => self.flash(format!("Invalid job ID regex pattern: {e}"), 3),
            }
        }
        stats
    }

    // ── Drawing ──────────────────────────────────────────────

    pub fn draw(&mut self, frame: &mut Frame) {
        // Only the first frame supplies defaults. Resizing must not toggle panels.
        if self.use_default_panels {
            self.visible_widgets.stdout = frame.area().width >= 2 * MIN_TABLE_WIDTH;
            self.use_default_panels = false;
        }
        self.filter_tree.open = self.visible_widgets.filters;

        let layout = build_frame(frame, &self.visible_widgets);
        self.split_width = layout
            .right_widgets
            .first()
            .map_or(0, |(_, right)| layout.table.width + right.width);

        self.draw_titlebar(frame, layout.titlebar);
        self.draw_statusbar(frame, layout.statusbar);

        self.sync_widgets_to_focused_job();

        // Filter sidebar
        if let Some(sidebar_area) = layout.sidebar {
            self.filter_tree.render(
                frame,
                sidebar_area,
                self.focus == FocusWidget::Sidebar,
                &self.params,
                &self.known_states,
                &self.known_partitions,
                &self.known_qos,
                &self.known_nodes,
            );
        }

        // Job table
        self.table.render(
            frame,
            layout.table,
            &self.visible_fields,
            &self.sort_fields,
            self.focus == FocusWidget::Table,
        );

        // Right-panel and bottom-panel widgets
        for (kind, area) in layout
            .right_widgets
            .iter()
            .chain(layout.bottom_widgets.iter())
        {
            self.render_widget_by_kind(frame, kind, *area);
        }

        // Popups
        if let Some(popup) = &mut self.detail_popup {
            if popup.is_loading() && !self.job_detail_resolver.is_pending(&popup.job_id) {
                let refresh_failed = self.job_detail_resolver.refresh_failed(&popup.job_id);
                let detail = self.job_detail_resolver.get_cached(&popup.job_id);
                popup.finish(detail.map(|d| &d.all), refresh_failed);
                if !popup.has_scheduling() {
                    self.pending_lookup = None;
                }
            }
            popup.render(frame, popup_rect(frame.area(), 90, 85));
        }

        if self.widget_sel.visible {
            let custom_count = self.visible_widgets.custom.len();
            let pct_h = (45 + custom_count as u16 * 3).min(80);
            let r = popup_rect(frame.area(), 50, pct_h);
            self.widget_sel.render(frame, r, &self.visible_widgets);
        }

        if self.field_sel.visible {
            let r = popup_rect(frame.area(), 75, 75);
            self.field_sel.render(frame, r);
        }

        if !self.pending_cancel.ids.is_empty() {
            let height = if self.pending_cancel.arrays > 0 {
                40
            } else {
                25
            };
            let r = popup_rect(frame.area(), 60, height);
            self.draw_cancel_confirm(frame, r);
        }

        if let Some(help) = &mut self.help {
            help.render(frame, popup_rect(frame.area(), 75, 85));
        }
    }

    fn render_widget_by_kind(&mut self, frame: &mut Frame, kind: &WidgetKind, area: Rect) {
        match kind {
            WidgetKind::Script => {
                self.script
                    .render_inline(frame, area, self.focus == FocusWidget::Script);
            }
            WidgetKind::Stdout => {
                let focused = self.focus == FocusWidget::Stdout;
                self.stdout_widget.render_inline(frame, area, focused);
            }
            WidgetKind::Stderr => {
                let focused = self.focus == FocusWidget::Stderr;
                self.stderr_widget.render_inline(frame, area, focused);
            }
            WidgetKind::Custom(i) => {
                let focused = self.focus == FocusWidget::Custom(*i);
                if let Some(cw) = self.custom_widgets.get_mut(*i) {
                    cw.render_inline(frame, area, focused);
                }
            }
            WidgetKind::Filters => {}
        }
    }

    fn sync_widgets_to_focused_job(&mut self) {
        if let Some(job) = self.table.focused_job() {
            let id = job.job_id.clone();
            let name = job.name.clone();
            let work_dir = job.work_dir.clone();
            self.script.ensure_job(&id, &name);
            // A hidden log pane is cleared rather than kept in step, so it
            // stops watching a file that `on_timer` does not drain.
            if self.visible_widgets.stdout {
                self.stdout_widget.ensure_job(&id);
            } else {
                self.stdout_widget.clear_job();
            }
            if self.visible_widgets.stderr {
                self.stderr_widget.ensure_job(&id);
            } else {
                self.stderr_widget.clear_job();
            }
            for (cw, def) in self
                .custom_widgets
                .iter_mut()
                .zip(&self.visible_widgets.custom)
            {
                if def.visible {
                    cw.ensure_job(&id, work_dir.as_deref());
                } else {
                    cw.clear_job();
                }
            }

            // The resolver keeps only the latest request. A queue refresh
            // must not replace the job being inspected while it loads.
            if self.detail_popup.is_none() {
                self.job_detail_resolver.request(&id);
            }
            self.push_resolved_details();
        } else {
            self.script.clear_job();
            self.stdout_widget.clear_job();
            self.stderr_widget.clear_job();
            for cw in &mut self.custom_widgets {
                cw.clear_job();
            }
        }
    }

    /// Push newly resolved job details to widgets after polling the resolver.
    fn push_resolved_details(&mut self) {
        let Some(job) = self.table.focused_job() else {
            return;
        };
        if let Some(d) = self.job_detail_resolver.get_cached(&job.job_id) {
            self.stdout_widget.set_detail(d);
            self.stderr_widget.set_detail(d);
            self.script.set_detail(d);
        }
    }

    fn draw_statusbar(&self, frame: &mut Frame, area: Rect) {
        render_statusbar(
            frame,
            area,
            self.table.counts,
            &self.focus,
            self.filter_tree.is_editing(),
        );
    }

    fn draw_titlebar(&self, frame: &mut Frame, area: Rect) {
        let flash = if let Some(deadline) = self.notice_expires {
            if Instant::now() < deadline {
                Some(self.notice.as_str())
            } else {
                None
            }
        } else {
            None
        };

        render_titlebar(frame, area, &self.login_user, flash);
    }

    fn draw_cancel_confirm(&self, frame: &mut Frame, area: Rect) {
        frame.render_widget(Clear, area);

        let count = self.pending_cancel.ids.len();
        let preview = self.pending_cancel.ids[..count.min(3)].join(", ");
        let more = if count > 3 { ", …" } else { "" };
        let arrays = self.pending_cancel.arrays;
        let msg = if arrays > 0 {
            let noun = if arrays == 1 { "array" } else { "arrays" };
            let jobs = match count - arrays {
                0 => String::new(),
                1 => " and 1 job".into(),
                n => format!(" and {n} jobs"),
            };
            format!(
                "Cancel {arrays} whole {noun}{jobs}? (y/n)\nIncludes tasks hidden by filters.\n{preview}{more}"
            )
        } else {
            let noun = if count == 1 { "job" } else { "jobs" };
            format!("Cancel {count} selected {noun}? (y/n)\n{preview}{more}")
        };

        let blk = Block::default()
            .title(Line::from(" \u{25c6} Confirm Cancel \u{25c6} ").centered())
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(THEME.error))
            .style(Style::default().bg(THEME.popup_bg));

        let widget = Paragraph::new(msg)
            .style(Style::default().fg(THEME.pending))
            .block(blk)
            .wrap(Wrap { trim: true })
            .centered();

        frame.render_widget(widget, area);
    }

    // ── Input handling ───────────────────────────────────────

    fn process_input(&mut self) -> Result<()> {
        use std::sync::mpsc::RecvTimeoutError;

        // Wait for the next event, but time out so a dead input thread (a
        // dropped sender) is detected instead of blocking the UI forever.
        let first = match self.input.rx.recv_timeout(Duration::from_millis(500)) {
            Ok(sig) => sig,
            Err(RecvTimeoutError::Timeout) => return Ok(()),
            Err(RecvTimeoutError::Disconnected) => {
                color_eyre::eyre::bail!("input worker thread stopped unexpectedly");
            }
        };

        // Drain every additional pending event so stale timers that
        // accumulated while the terminal was unfocused are collapsed
        // into a single tick instead of each triggering a full draw.
        let mut events = vec![first];
        while let Ok(sig) = self.input.rx.try_recv() {
            events.push(sig);
        }

        let mut had_timer = false;
        for sig in events {
            match sig {
                Signal::Keyboard(k) if k.kind == KeyEventKind::Press => self.on_keypress(k),
                Signal::Mouse(m) => self.on_mouse(m),
                Signal::TermResize(_, _) => {}
                Signal::Timer => had_timer = true,
                _ => {}
            }
        }

        if had_timer {
            self.on_timer();
        }

        Ok(())
    }

    fn on_keypress(&mut self, key: KeyEvent) {
        if let Some(help) = &mut self.help {
            match key.code {
                KeyCode::Up => help.offset = help.offset.saturating_sub(1),
                KeyCode::Down => help.offset = help.offset.saturating_add(1),
                KeyCode::PageUp => help.offset = help.offset.saturating_sub(help.page),
                KeyCode::PageDown => help.offset = help.offset.saturating_add(help.page),
                KeyCode::Home => help.offset = 0,
                KeyCode::End => help.offset = u16::MAX,
                _ => self.help = None,
            }
            return;
        }

        // ── Popup-level dispatch (highest priority) ──
        if let Some(popup) = &mut self.detail_popup {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.detail_popup = None;
                    self.pending_lookup = None;
                }
                KeyCode::Char('r') if key.modifiers.is_empty() => {
                    self.job_detail_resolver.refresh(&popup.job_id);
                    popup.begin_refresh();
                }
                code => popup.handle_key(code),
            }
            return;
        }

        if !self.pending_cancel.ids.is_empty() {
            match key.code {
                KeyCode::Char('y') => self.do_cancel(),
                KeyCode::Char('n') | KeyCode::Esc => self.pending_cancel = CancelTargets::default(),
                _ => {}
            }
            return;
        }

        if self.widget_sel.visible {
            let (action, removed) = self
                .widget_sel
                .handle_key_with_removal(key, &mut self.visible_widgets);
            match action {
                WidgetSelectorAction::Dismiss => self.widget_sel.visible = false,
                WidgetSelectorAction::Changed => {
                    self.sync_custom_widget_instances(removed);
                    self.filter_tree.open = self.visible_widgets.filters;
                    if self.visible_widgets.filters {
                        self.filter_tree.sync_from_params(&self.params);
                    } else {
                        self.filter_tree.editing = false;
                    }
                    if !self.is_widget_visible(&self.focus) {
                        self.focus = FocusWidget::Table;
                    }
                }
                WidgetSelectorAction::Save => match save_layout(&self.visible_widgets) {
                    Ok(_) => self.flash("Layout settings saved".into(), 3),
                    Err(e) => self.flash(format!("Failed to save layout: {}", e), 3),
                },
                WidgetSelectorAction::Noop => {}
            }
            return;
        }

        if self.field_sel.visible {
            let action = self.field_sel.handle_key(key);
            match action {
                FieldAction::Dismiss => self.field_sel.visible = false,
                FieldAction::Confirm => {
                    self.visible_fields = self.field_sel.active.clone();
                    self.sort_fields = self.field_sel.sort_list.clone();
                    self.submit_reload();
                }
                FieldAction::Save => {
                    self.visible_fields = self.field_sel.active.clone();
                    self.sort_fields = self.field_sel.sort_list.clone();
                    match save_columns(&self.visible_fields, &self.sort_fields) {
                        Ok(_) => self.flash("Column settings saved".into(), 3),
                        Err(e) => self.flash(format!("Failed to save columns: {}", e), 3),
                    }
                }
                FieldAction::Noop => {}
            }
            return;
        }

        // If editing a text field in the sidebar, send all keys there
        if self.focus == FocusWidget::Sidebar && self.filter_tree.is_editing() {
            self.on_sidebar_key(key);
            return;
        }

        // ── Global keys ──
        match (key.modifiers, key.code) {
            (_, KeyCode::Esc) => {
                if self.focus != FocusWidget::Table {
                    self.focus = FocusWidget::Table;
                } else {
                    self.alive = false;
                }
                return;
            }
            (KeyModifiers::CONTROL, KeyCode::Char('c')) => {
                match &self.focus {
                    FocusWidget::Script => {
                        self.copy_and_flash(&self.script.body.clone(), "Script contents");
                    }
                    FocusWidget::Stdout => {
                        self.copy_and_flash(&self.stdout_widget.content.clone(), "Stdout contents");
                    }
                    FocusWidget::Stderr => {
                        self.copy_and_flash(&self.stderr_widget.content.clone(), "Stderr contents");
                    }
                    FocusWidget::Custom(i) => {
                        if let Some(cw) = self.custom_widgets.get(*i) {
                            let title = cw.title.clone();
                            let content = cw.content.clone();
                            self.copy_and_flash(&content, &format!("{} contents", title));
                        }
                    }
                    FocusWidget::Sidebar | FocusWidget::Table => {
                        self.field_sel = FieldSelector::new(
                            self.visible_fields.clone(),
                            self.sort_fields.clone(),
                        );
                        self.field_sel.visible = true;
                    }
                }
                return;
            }
            (_, KeyCode::Tab) => {
                self.cycle_focus(true);
                return;
            }
            (_, KeyCode::BackTab) => {
                self.cycle_focus(false);
                return;
            }
            (KeyModifiers::CONTROL, KeyCode::Char('w')) => {
                self.widget_sel.visible = true;
                return;
            }
            (_, KeyCode::Char(ch @ ('[' | ']'))) => {
                self.adjust_split(if ch == '[' { -5 } else { 5 });
                return;
            }
            (_, KeyCode::Char('+')) | (_, KeyCode::Char('=')) => {
                self.adjust_refresh(1);
                return;
            }
            (_, KeyCode::Char('-')) | (_, KeyCode::Char('_')) => {
                self.adjust_refresh(-1);
                return;
            }
            (_, KeyCode::Char('?')) => {
                self.help = Some(HelpPopup::default());
                return;
            }
            _ => {}
        }

        // ── Focus-specific dispatch ──
        match &self.focus {
            FocusWidget::Table => self.on_table_key(key),
            FocusWidget::Script
            | FocusWidget::Stdout
            | FocusWidget::Stderr
            | FocusWidget::Custom(_) => {
                let focus = self.focus.clone();
                self.on_widget_key(key, &focus);
            }
            FocusWidget::Sidebar => self.on_sidebar_key(key),
        }
    }

    fn on_table_key(&mut self, key: KeyEvent) {
        match (key.modifiers, key.code) {
            (KeyModifiers::NONE, KeyCode::Enter) => {
                if let Some(job) = self.table.focused_job() {
                    self.job_detail_resolver.request(&job.job_id);
                    let mut popup = JobDetailPopup::new(job.job_id.clone());
                    if job.state == JobState::Pending {
                        self.pending_lookup = PendingLookup::new(&self.rt, &job.job_id);
                        popup.pending(self.pending_lookup.is_some());
                    }
                    self.detail_popup = Some(popup);
                } else if self.table.jobs.is_empty() {
                    self.flash("No job selected.".into(), 3);
                } else {
                    self.flash("Press g to expand the array and choose a task.".into(), 3);
                }
            }
            (_, KeyCode::Up) => {
                self.table.retreat();
            }
            (_, KeyCode::Down) => {
                self.table.advance();
            }
            (_, KeyCode::Char(' ')) => self.table.flip_selection(),
            (KeyModifiers::NONE, KeyCode::Char('g')) => {
                if let Err(message) = self.table.toggle_arrays() {
                    self.flash(message.into(), 5);
                }
            }
            (KeyModifiers::CONTROL, KeyCode::Char('a')) => {
                if self.table.everything_marked() {
                    self.table.unmark_all();
                } else {
                    self.table.mark_all();
                }
            }
            (KeyModifiers::NONE, KeyCode::Char('i')) => {
                if let Some((ids, label)) = self.table.clipboard_ids() {
                    self.copy_and_flash(&ids, label);
                } else {
                    self.flash("No job selected.".into(), 3);
                }
            }
            (KeyModifiers::CONTROL, KeyCode::Char('x')) => {
                // Refreshes can change the table while the prompt is open.
                self.pending_cancel = self.table.cancel_targets();
                if self.pending_cancel.ids.is_empty() {
                    self.flash("No jobs selected for cancellation.".into(), 3);
                }
            }
            _ => {}
        }
    }

    fn on_widget_key(&mut self, key: KeyEvent, widget: &FocusWidget) {
        match (key.modifiers, key.code) {
            (KeyModifiers::SHIFT, KeyCode::Up) => {
                self.table.retreat();
            }
            (KeyModifiers::SHIFT, KeyCode::Down) => {
                self.table.advance();
            }
            _ => match widget {
                FocusWidget::Script => self.script.handle_key(key),
                FocusWidget::Stdout => self.stdout_widget.handle_key(key),
                FocusWidget::Stderr => self.stderr_widget.handle_key(key),
                FocusWidget::Custom(i) => {
                    if let Some(cw) = self.custom_widgets.get_mut(*i) {
                        cw.handle_key(key);
                    }
                }
                _ => {}
            },
        }
    }

    fn on_sidebar_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                // A pending refresh must leave the save result on screen.
                self.pending_filter_apply = false;
                if self.filter_tree.is_editing() {
                    if let Err(message) = self.filter_tree.commit_edit(&mut self.params) {
                        self.flash(format!("{message}. Filters not saved."), 3);
                        return;
                    }
                    self.submit_reload();
                }
                match save_filters(&self.params) {
                    Ok(_) => self.flash("Filter settings saved".into(), 3),
                    Err(e) => self.flash(format!("Failed to save filters: {}", e), 3),
                }
            }
            _ => {
                let action = self.filter_tree.handle_key(
                    key,
                    &mut self.params,
                    &self.known_states,
                    &self.known_partitions,
                    &self.known_qos,
                    &self.known_nodes,
                );
                if action == FilterTreeAction::Applied {
                    self.apply_search();
                }
            }
        }
    }

    fn focusable_widgets(&self) -> Vec<FocusWidget> {
        let mut items = vec![FocusWidget::Table];
        if self.visible_widgets.script {
            items.push(FocusWidget::Script);
        }
        if self.visible_widgets.stdout {
            items.push(FocusWidget::Stdout);
        }
        if self.visible_widgets.stderr {
            items.push(FocusWidget::Stderr);
        }
        for (i, c) in self.visible_widgets.custom.iter().enumerate() {
            if c.visible {
                items.push(FocusWidget::Custom(i));
            }
        }
        if self.visible_widgets.filters {
            items.push(FocusWidget::Sidebar);
        }
        items
    }

    fn cycle_focus(&mut self, forward: bool) {
        let items = self.focusable_widgets();
        if items.len() <= 1 {
            return;
        }
        let current = items.iter().position(|p| *p == self.focus).unwrap_or(0);
        let next = if forward {
            (current + 1) % items.len()
        } else {
            (current + items.len() - 1) % items.len()
        };
        self.focus = items[next].clone();
    }

    fn is_widget_visible(&self, widget: &FocusWidget) -> bool {
        match widget {
            FocusWidget::Table => true,
            FocusWidget::Script => self.visible_widgets.script,
            FocusWidget::Stdout => self.visible_widgets.stdout,
            FocusWidget::Stderr => self.visible_widgets.stderr,
            FocusWidget::Sidebar => self.visible_widgets.filters,
            FocusWidget::Custom(i) => self
                .visible_widgets
                .custom
                .get(*i)
                .is_some_and(|c| c.visible),
        }
    }

    /// Keep custom_widgets vec in sync with visible_widgets.custom definitions.
    fn sync_custom_widget_instances(&mut self, removed: Option<usize>) {
        if let Some(index) = removed {
            // Each pane owns its file subscription. Move surviving panes with their definitions.
            if index < self.custom_widgets.len() {
                self.custom_widgets.remove(index);
                for (i, pane) in self.custom_widgets.iter_mut().enumerate().skip(index) {
                    pane.def_index = i;
                }
            }
            match self.focus {
                FocusWidget::Custom(i) if i == index => self.focus = FocusWidget::Table,
                FocusWidget::Custom(i) if i > index => self.focus = FocusWidget::Custom(i - 1),
                _ => {}
            }
        }

        let defs = &self.visible_widgets.custom;
        while self.custom_widgets.len() < defs.len() {
            let i = self.custom_widgets.len();
            let def = &defs[i];
            self.custom_widgets.push(CustomOutputWidget::new(
                i,
                def.title.clone(),
                def.filename.clone(),
            ));
        }
    }

    fn on_mouse(&mut self, _ev: MouseEvent) {}

    fn on_timer(&mut self) {
        // Poll for completed job list fetch
        if let Some(result) = self.job_fetcher.poll() {
            match result {
                Ok(jobs) => self.apply_fetched_jobs(jobs),
                Err(e) => {
                    self.pending_filter_apply = false;
                    self.flash(format!("Auto-refresh failed: {}", e), 3);
                    // Wait the full interval before trying again, as after a
                    // good fetch, instead of retrying on the next tick.
                    self.refreshed_at = Instant::now();
                }
            }
        }

        // Submit new fetch if interval elapsed and none in-flight
        if !self.job_fetcher.in_flight
            && !self.field_sel.visible
            && !self.widget_sel.visible
            && self.refreshed_at.elapsed().as_secs() >= self.refresh_secs
        {
            self.submit_reload();
        }

        // Poll job detail resolver and push results to widgets
        self.job_detail_resolver.poll();
        self.push_resolved_details();
        if let (Some(popup), Some(lookup)) = (&mut self.detail_popup, &mut self.pending_lookup) {
            while let Some(info) = lookup.poll(&self.rt) {
                popup.update_pending(info);
            }
        }

        // Poll all visible widgets for file/content updates
        if self.visible_widgets.script {
            self.script.poll_updates();
        }
        if self.visible_widgets.stdout {
            self.stdout_widget.poll_updates();
        }
        if self.visible_widgets.stderr {
            self.stderr_widget.poll_updates();
        }
        for (i, c) in self.visible_widgets.custom.iter().enumerate() {
            if c.visible
                && let Some(cw) = self.custom_widgets.get_mut(i)
            {
                cw.poll_updates();
            }
        }
    }

    // ── Helpers ──────────────────────────────────────────────

    /// Copy text to the system clipboard via the OSC 52 escape sequence.
    /// Works over SSH and inside tmux without requiring X11/Wayland.
    /// Returns whether the escape sequence was actually written.
    fn copy_to_clipboard(&self, text: &str) -> bool {
        use std::io::Write;
        let encoded = BASE64.encode(text);
        let seq = format!("\x1b]52;c;{}\x07", encoded);
        let mut out = std::io::stdout();
        out.write_all(seq.as_bytes())
            .and_then(|_| out.flush())
            .is_ok()
    }

    /// Copy `text` and flash whether it succeeded or failed.
    fn copy_and_flash(&mut self, text: &str, label: &str) {
        if self.copy_to_clipboard(text) {
            self.flash(format!("{} copied", label), 3);
        } else {
            self.flash("Clipboard copy failed".into(), 3);
        }
    }

    fn adjust_split(&mut self, step: i16) {
        let width = self.split_width;
        if width == 0 {
            return;
        }
        // Start at the visible divider, even when a minimum moved it.
        let current = table_width(width, self.visible_widgets.table_percent);
        let percent = (u32::from(current) * 100 + u32::from(width / 2)) / u32::from(width);
        let next = (percent as u16).saturating_add_signed(step).clamp(10, 90);
        if table_width(width, Some(next)) != current {
            self.visible_widgets.table_percent = Some(next);
        }
    }

    /// Adjust the auto-refresh interval (clamped to 1–60s) and persist it.
    fn adjust_refresh(&mut self, delta: i64) {
        let new = (self.refresh_secs as i64 + delta).clamp(1, 60) as u64;
        if new == self.refresh_secs {
            return;
        }
        self.refresh_secs = new;
        match save_settings(&SavedSettings { refresh_secs: new }) {
            Ok(_) => self.flash(format!("Refresh interval: {}s", new), 3),
            Err(e) => self.flash(
                format!("Refresh interval: {}s (save failed: {})", new, e),
                3,
            ),
        }
    }

    fn flash(&mut self, msg: String, secs: u64) {
        self.notice = msg;
        self.notice_expires = Some(Instant::now() + Duration::from_secs(secs));
    }

    fn apply_search(&mut self) {
        self.flash("Applying filters...".into(), 3);
        self.pending_filter_apply = true;
        self.submit_reload();
    }

    fn filter_summary(&self) -> String {
        let mut parts = Vec::new();

        match self.params.user_filter() {
            UserFilter::All => {}
            UserFilter::Exact(name) => parts.push(format!("user={name}")),
            UserFilter::Regex(pattern) => parts.push(format!("user_regex={pattern}")),
        }
        if let Some(account) = &self.params.account {
            parts.push(format!("account={account}"));
        }
        if !self.params.statuses.is_empty() {
            let s = self
                .params
                .statuses
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(",");
            parts.push(format!("state={}", s));
        }
        if !self.params.partitions.is_empty() {
            parts.push(format!("partition={}", self.params.partitions.join(",")));
        }
        if !self.params.qos.is_empty() {
            parts.push(format!("qos={}", self.params.qos.join(",")));
        }
        if let Some(ref n) = self.params.name_pattern {
            parts.push(format!("name_regex={}", n));
        }
        if let Some(pattern) = &self.params.job_id_pattern {
            parts.push(format!("job_id_regex={pattern}"));
        }
        if !self.params.nodes.is_empty() {
            parts.push(format!("nodes={}", self.params.nodes.join(",")));
        }

        if parts.is_empty() {
            "No filters applied".to_string()
        } else {
            parts.join(", ")
        }
    }

    /// Fetch hidden fields needed for grouping, custom widgets and local filters.
    fn format_codes(
        visible: &[JobField],
        needs_work_dir: bool,
        needs_user: bool,
        needs_name: bool,
    ) -> Vec<&'static str> {
        let mut codes: Vec<&'static str> = visible.iter().map(|f| f.format_code()).collect();

        for (needed, code) in [
            (needs_work_dir, "%Z"),
            (needs_user, "%u"),
            (needs_name, "%j"),
            (true, "%i"),
            (true, "%T"),
        ] {
            if needed && !codes.contains(&code) {
                codes.push(code);
            }
        }

        codes
    }

    fn rebuild_format(&mut self) {
        let codes = Self::format_codes(
            &self.visible_fields,
            self.visible_widgets.custom.iter().any(|c| c.visible),
            matches!(self.params.user_filter(), UserFilter::Regex(_)),
            self.params
                .name_pattern
                .as_deref()
                .is_some_and(|p| !p.is_empty()),
        );

        self.params.fmt = codes.join(FIELD_SEP);

        self.params.ordering.clear();
        if !self.sort_fields.is_empty() {
            for sf in &self.sort_fields {
                let code = sf.field.format_code().trim_start_matches('%');
                let asc = matches!(sf.direction, SortDirection::Asc);
                self.params.ordering.push((code.to_string(), asc));
            }

            if let Some(first) = self.sort_fields.first() {
                let idx = self
                    .visible_fields
                    .iter()
                    .position(|f| std::mem::discriminant(f) == std::mem::discriminant(&first.field))
                    .unwrap_or(0);
                self.table.primary_sort_col = idx;
                self.table.sort_asc = matches!(first.direction, SortDirection::Asc);
            }
        } else {
            self.params.ordering.push(("i".to_string(), true));
            self.table.primary_sort_col = 0;
            self.table.sort_asc = true;
        }
    }

    fn do_cancel(&mut self) {
        let CancelTargets { ids, arrays } = std::mem::take(&mut self.pending_cancel);
        let count = ids.len();
        let report = self.rt.block_on(cancel_jobs(ids));
        self.submit_reload();
        if report.errors.is_empty() && arrays > 0 {
            self.flash(
                format!("Cancellation confirmed for {count} target(s), refreshing..."),
                3,
            );
        } else if report.errors.is_empty() {
            self.flash(
                format!("Cancelled {} job(s), refreshing...", report.confirmed),
                3,
            );
        } else {
            self.flash(
                format!(
                    "{} of {count} cancellations confirmed. {}",
                    report.confirmed,
                    report.errors.join(" | ")
                ),
                10,
            );
        }
    }
}

#[derive(Default)]
struct HelpPopup {
    offset: u16,
    page: u16,
}

impl HelpPopup {
    fn render(&mut self, frame: &mut Frame, area: Rect) {
        frame.render_widget(Clear, area);
        let block = Block::bordered()
            .title(Line::from(" \u{25c6} Keybindings \u{25c6} ").centered())
            .title_bottom(" Esc close · ↑↓ scroll · PgUp/PgDn · Home/End ")
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(THEME.accent))
            .style(Style::default().bg(THEME.popup_bg));
        let inner = block.inner(area);
        let widget = Paragraph::new(help_lines()).wrap(Wrap { trim: false });
        self.page = inner.height;
        let rows = widget.line_count(inner.width) as u16;
        self.offset = self.offset.min(rows.saturating_sub(self.page));
        frame.render_widget(widget.block(block).scroll((self.offset, 0)), area);
    }
}

/// Build the keybinding reference shown in the help overlay.
fn help_lines() -> Vec<Line<'static>> {
    let header = |t: &'static str| {
        Line::from(Span::styled(
            t,
            Style::default()
                .fg(THEME.heading)
                .add_modifier(Modifier::BOLD),
        ))
    };
    let row = |k: &'static str, d: &'static str| {
        Line::from(vec![
            Span::styled(format!("  {:<18}", k), Style::default().fg(THEME.key)),
            Span::styled(d, Style::default().fg(THEME.text)),
        ])
    };

    vec![
        header("  Global"),
        row("Tab / Shift+Tab", "Cycle focus between panels"),
        row("Ctrl+W", "Widget layout"),
        row("[ / ]", "Narrow / widen job table"),
        row("+ / -", "Refresh interval"),
        row("?", "Toggle this help"),
        row("Esc", "Back to table, or quit"),
        Line::raw(""),
        header("  Job table"),
        row("Up / Down", "Navigate jobs"),
        row("Enter", "Show job details"),
        row("g", "Group / expand job arrays"),
        row("Space", "Mark / unmark job"),
        row("Ctrl+A", "Select / deselect all"),
        row("i", "Copy marked or focused job IDs"),
        row("Ctrl+X", "Cancel selected jobs"),
        row("Ctrl+C", "Column configuration"),
        Line::raw(""),
        header("  Script / log / custom panels"),
        row("Up/Dn PgUp/PgDn", "Scroll"),
        row("Ctrl+U / Ctrl+D", "Page up / down"),
        row("Shift+Up/Down", "Switch to prev / next job"),
        row("Ctrl+C", "Copy panel contents"),
        Line::raw(""),
        header("  Log / custom panels only"),
        row("f", "Toggle follow"),
        row("End", "Jump to bottom and follow"),
        row("Home", "Jump to top and stop following"),
        Line::raw(""),
        header("  Filter sidebar"),
        row("Up / Down", "Navigate"),
        row("Enter", "Edit or apply field / toggle item"),
        row("Left / Right", "Move within a filter"),
        row("Home / End", "Start / end of filter"),
        row("Ctrl+U / Ctrl+W", "Clear field / delete previous word"),
        row("Ctrl+S", "Apply edit and save filters"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Job;
    use crate::backend::query::decode_squeue_output;

    fn job_with_user(user: &str) -> Job {
        Job {
            user: user.to_string(),
            ..Job::default()
        }
    }

    #[test]
    fn regex_filter_retains_matching_rows() {
        let mut jobs = vec![
            job_with_user("alice"),
            job_with_user("bob"),
            job_with_user("alba"),
        ];
        let stat = Dashboard::apply_regex_filter(&mut jobs, "^al", |j| &j.user).unwrap();
        assert_eq!(jobs.len(), 2);
        assert!(stat.is_some());
    }

    #[test]
    fn regex_filter_reports_none_when_nothing_removed() {
        let mut jobs = vec![job_with_user("alice"), job_with_user("alba")];
        let stat = Dashboard::apply_regex_filter(&mut jobs, "^al", |j| &j.user).unwrap();
        assert_eq!(jobs.len(), 2);
        assert!(stat.is_none());
    }

    #[test]
    fn regex_filter_empty_pattern_is_a_noop() {
        let mut jobs = vec![job_with_user("alice")];
        let stat = Dashboard::apply_regex_filter(&mut jobs, "", |j| &j.user).unwrap();
        assert!(stat.is_none());
        assert_eq!(jobs.len(), 1);
    }

    #[test]
    fn regex_filter_errors_on_invalid_pattern() {
        let mut jobs = vec![job_with_user("alice")];
        assert!(Dashboard::apply_regex_filter(&mut jobs, "[", |j| &j.user).is_err());
    }

    #[test]
    fn format_codes_follow_the_visible_columns() {
        let codes = Dashboard::format_codes(&[JobField::Id, JobField::State], false, false, false);
        assert_eq!(codes, vec!["%i", "%T"]);
    }

    #[test]
    fn a_hidden_user_column_is_still_fetched_for_the_filter() {
        let codes = Dashboard::format_codes(&[JobField::Id], false, true, false);
        assert!(codes.contains(&"%u"), "codes were {:?}", codes);
    }

    #[test]
    fn a_hidden_name_column_is_still_fetched_for_the_filter() {
        let codes = Dashboard::format_codes(&[JobField::Id], false, false, true);
        assert!(codes.contains(&"%j"), "codes were {:?}", codes);
    }

    #[test]
    fn a_visible_column_is_not_requested_twice() {
        let codes = Dashboard::format_codes(
            &[
                JobField::Id,
                JobField::User,
                JobField::Name,
                JobField::WorkDir,
            ],
            true,
            true,
            true,
        );
        assert_eq!(
            codes,
            vec!["%i", "%u", "%j", "%Z", "%T"],
            "forced codes should not duplicate visible ones"
        );
    }

    #[test]
    fn user_filter_still_matches_when_the_column_is_hidden() {
        let codes = Dashboard::format_codes(&[JobField::Id, JobField::State], false, true, false);
        let fmt = codes.join(FIELD_SEP);
        let raw = format!(
            "1{sep}RUNNING{sep}alice\n2{sep}RUNNING{sep}bob\n",
            sep = FIELD_SEP
        );

        let mut jobs = decode_squeue_output(&raw, &fmt);
        assert_eq!(jobs.len(), 2);

        Dashboard::apply_regex_filter(&mut jobs, "alice", |j| &j.user).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].user, "alice");
    }

    #[test]
    fn every_key_in_the_help_overlay_is_in_the_readme() {
        let readme = include_str!("../README.md");
        let mut checked = 0;
        for line in help_lines() {
            let [key, _] = line.spans.as_slice() else {
                continue;
            };
            for group in key.content.split_whitespace() {
                // In "Shift+Up/Down" both arrows need Shift. A spaced slash
                // separates independent bindings such as "Tab / Shift+Tab".
                let modifier = group.split_once('+').map(|(prefix, _)| prefix);
                for k in group.split('/').filter(|k| !k.is_empty()) {
                    let k = match k {
                        "Dn" => "Down",
                        "PgUp" => "PageUp",
                        "PgDn" => "PageDown",
                        k => k,
                    };
                    let binding = match modifier {
                        Some(m) if !k.contains('+') => format!("{m}+{k}"),
                        _ => k.to_owned(),
                    };
                    assert!(
                        readme.contains(&format!("`{binding}`")),
                        "README.md does not mention `{binding}` from the help overlay"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "no keybindings found in the help overlay");
    }
}
