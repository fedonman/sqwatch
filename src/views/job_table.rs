mod arrays;

use std::collections::HashSet;

use arrays::JobRow;
use ratatui::{
    Frame,
    layout::{Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table, TableState},
};

use crate::backend::{Job, JobState};
use crate::views::fields::{JobField, OrderedField, SortDirection};
use crate::views::theme::{THEME, Theme};

pub struct JobTable {
    pub tbl_state: TableState,
    /// Filtered squeue output, including tasks hidden by grouping.
    pub jobs: Vec<Job>,
    rows: Vec<JobRow>,
    grouped: bool,
    pub(crate) counts: [Option<u64>; 3],
    pub marked: Vec<usize>,
    pub primary_sort_col: usize,
    pub sort_asc: bool,
}

#[derive(Default)]
pub(crate) struct CancelTargets {
    pub ids: Vec<String>,
    pub arrays: usize,
}

impl Default for JobTable {
    fn default() -> Self {
        Self::new()
    }
}

impl JobTable {
    pub fn new() -> Self {
        Self {
            tbl_state: TableState::default(),
            jobs: Vec::new(),
            rows: Vec::new(),
            grouped: false,
            counts: [Some(0); 3],
            marked: Vec::new(),
            primary_sort_col: 0,
            sort_asc: true,
        }
    }

    pub fn set_jobs(&mut self, data: Vec<Job>) {
        self.rebuild_rows(Some(data));
    }

    pub fn toggle_arrays(&mut self) -> Result<(), &'static str> {
        if self
            .marked
            .iter()
            .filter_map(|&i| self.rows.get(i))
            .any(|row| row.parent(&self.jobs).is_some())
        {
            return Err("Unmark array tasks or groups before changing views.");
        }
        self.grouped = !self.grouped;
        self.rebuild_rows(None);
        Ok(())
    }

    fn rebuild_rows(&mut self, replacement: Option<Vec<Job>>) {
        let data = replacement.as_deref().unwrap_or(&self.jobs);
        let (rows, counts) = arrays::rows(data, self.grouped);
        // A mark must keep the same target and scope. Only the cursor may
        // follow an array when squeue changes how it compresses pending tasks.
        let marked_ids: HashSet<_> = self
            .marked
            .iter()
            .filter_map(|&i| self.rows.get(i))
            .map(|row| row.key(&self.jobs))
            .collect();

        self.marked = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| marked_ids.contains(&row.key(data)))
            .map(|(i, _)| i)
            .collect();

        let selected = self.tbl_state.selected();
        let focused = selected.and_then(|i| self.rows.get(i)).and_then(|old| {
            let key = old.key(&self.jobs);
            rows.iter()
                .position(|row| row.key(data) == key)
                .or_else(|| {
                    let parent = old.parent(&self.jobs)?;
                    rows.iter().position(|row| row.parent(data) == Some(parent))
                })
        });
        self.tbl_state.select(
            focused
                .or_else(|| selected.filter(|&i| i < rows.len()))
                .or_else(|| (!rows.is_empty()).then_some(0)),
        );
        self.rows = rows;
        self.counts = counts;
        if let Some(data) = replacement {
            self.jobs = data;
        }
    }

    pub fn flip_selection(&mut self) {
        if let Some(idx) = self.tbl_state.selected() {
            if self.marked.contains(&idx) {
                self.marked.retain(|&i| i != idx);
            } else {
                self.marked.push(idx);
            }
        }
    }

    pub fn everything_marked(&self) -> bool {
        !self.rows.is_empty() && self.marked.len() == self.rows.len()
    }

    pub fn mark_all(&mut self) {
        self.marked = (0..self.rows.len()).collect();
    }

    pub fn unmark_all(&mut self) {
        self.marked.clear();
    }

    pub fn sync_sort(&mut self, visible: &[JobField], sort_fields: &[OrderedField]) {
        if let Some(first) = sort_fields.first() {
            let pos = visible
                .iter()
                .position(|f| std::mem::discriminant(f) == std::mem::discriminant(&first.field))
                .unwrap_or(0);
            self.primary_sort_col = pos;
            self.sort_asc = matches!(first.direction, SortDirection::Asc);
        }
    }

    pub fn advance(&mut self) -> bool {
        if self.rows.is_empty() {
            return false;
        }
        let prev = self.tbl_state.selected();
        let next = match prev {
            Some(i) if i >= self.rows.len() - 1 => 0,
            Some(i) => i + 1,
            None => 0,
        };
        self.tbl_state.select(Some(next));
        prev != Some(next)
    }

    pub fn retreat(&mut self) -> bool {
        if self.rows.is_empty() {
            return false;
        }
        let prev = self.tbl_state.selected();
        let next = match prev {
            Some(0) => self.rows.len() - 1,
            Some(i) => i - 1,
            None => 0,
        };
        self.tbl_state.select(Some(next));
        prev != Some(next)
    }

    fn column_widths(&self, area: Rect, visible: &[JobField]) -> Vec<u16> {
        // Use the table's normal allocation after borders and the selection marker.
        let marker = if self.tbl_state.selected().is_some() {
            3
        } else {
            0
        };
        let cells = Rect::new(marker, 0, area.width.saturating_sub(2 + marker), 1);
        let mut widths: Vec<_> = Layout::horizontal(visible.iter().map(JobField::width_hint))
            .spacing(1)
            .split(cells)
            .iter()
            .map(|column| column.width)
            .collect();
        let id = visible.iter().position(|f| *f == JobField::Id);
        let name = visible.iter().position(|f| *f == JobField::Name);
        if let (Some(id), Some(name)) = (id, name) {
            // Borrow at most half of Name so even a long range leaves the
            // state, duration and other fields at their original widths.
            let longest = self
                .rows
                .iter()
                .map(|row| row.key(&self.jobs).0.len())
                .max()
                .unwrap_or_default();
            let extra = longest
                .saturating_sub(usize::from(widths[id]))
                .min(usize::from(widths[name] / 2)) as u16;
            widths[id] += extra;
            widths[name] -= extra;
        }
        widths
    }

    pub fn render(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        visible: &[JobField],
        sort_fields: &[OrderedField],
        focused: bool,
    ) {
        if !sort_fields.is_empty() {
            self.sync_sort(visible, sort_fields);
        }

        if visible.is_empty() {
            let msg = Paragraph::new("No columns selected. Press 'c' to configure columns.")
                .style(Style::default().fg(THEME.pending))
                .block(Block::default().title("Warning").borders(Borders::ALL));
            frame.render_widget(msg, area);
            return;
        }

        let header_cells = visible.iter().map(|f| {
            let is_sorted = sort_fields
                .iter()
                .any(|of| of.field.heading() == f.heading());
            let indicator = if is_sorted {
                sort_fields
                    .iter()
                    .find(|of| of.field.heading() == f.heading())
                    .map(|of| match of.direction {
                        SortDirection::Asc => " \u{25b2}",
                        SortDirection::Desc => " \u{25bc}",
                    })
                    .unwrap_or("")
            } else {
                ""
            };

            let sty = Style::default()
                .fg(THEME.accent)
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::UNDERLINED);

            Cell::from(format!("{}{}", f.heading(), indicator)).style(sty)
        });

        let header = Row::new(header_cells)
            .style(Style::default().bg(THEME.header_bg))
            .height(1);

        let widths = self.column_widths(area, visible);
        let marked: HashSet<_> = self.marked.iter().copied().collect();
        let data_rows = self.rows.iter().enumerate().map(|(i, row)| {
            let is_marked = marked.contains(&i);
            let tint = match row {
                JobRow::Job(j) => state_color(&THEME, self.jobs[*j].state),
                JobRow::Array(_) => THEME.accent,
            };

            let row_style = if is_marked && !THEME.colors {
                Style::default().add_modifier(Modifier::REVERSED)
            } else if is_marked {
                Style::default()
                    .fg(THEME.marked_text)
                    .bg(tint)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(tint)
            };

            let JobRow::Job(j) = row else {
                return Row::default().style(row_style).height(1);
            };
            let job = &self.jobs[*j];
            let cells: Vec<Cell> = visible
                .iter()
                .zip(&widths)
                .map(|(f, &width)| {
                    let txt = match f {
                        JobField::Id => display_id(&job.job_id, usize::from(width)),
                        JobField::ArrayJobId => {
                            job.array_job_id.clone().unwrap_or_else(|| "-".into())
                        }
                        JobField::ArrayTaskId => {
                            job.array_task_id.clone().unwrap_or_else(|| "-".into())
                        }
                        JobField::Name => {
                            if job.name.chars().count() > 30 {
                                let truncated: String = job.name.chars().take(27).collect();
                                format!("{}...", truncated)
                            } else {
                                job.name.clone()
                            }
                        }
                        JobField::User => job.user.clone(),
                        JobField::State => job.state.to_string(),
                        JobField::Partition => job.partition.clone(),
                        JobField::QoS => job.qos.clone(),
                        JobField::Nodes => job.num_nodes.to_string(),
                        JobField::Node => job.nodelist.clone().unwrap_or_else(|| "-".into()),
                        JobField::CPUs => job.num_cpus.to_string(),
                        JobField::Gres => job.gres.clone().unwrap_or_else(|| "-".into()),
                        JobField::Time => job.time.clone(),
                        JobField::TimeLimit => job.time_limit.clone().unwrap_or_else(|| "-".into()),
                        JobField::TimeLeft => job.time_left.clone().unwrap_or_else(|| "-".into()),
                        JobField::Memory => job.min_memory.clone(),
                        JobField::Account => job.account.clone().unwrap_or_else(|| "-".into()),
                        JobField::Priority => job
                            .priority
                            .map(|p| p.to_string())
                            .unwrap_or_else(|| "-".into()),
                        JobField::WorkDir => job.work_dir.clone().unwrap_or_else(|| "-".into()),
                        JobField::SubmitTime => {
                            job.submit_time.clone().unwrap_or_else(|| "-".into())
                        }
                        JobField::StartTime => job.start_time.clone().unwrap_or_else(|| "-".into()),
                        JobField::EndTime => job.end_time.clone().unwrap_or_else(|| "-".into()),
                        JobField::PendReason => job.reason.clone().unwrap_or_else(|| "-".into()),
                    };
                    Cell::from(txt)
                })
                .collect();

            Row::new(cells).style(row_style).height(1)
        });

        let caption = if self.grouped {
            format!("{} rows · Arrays grouped (g)", self.rows.len())
        } else {
            format!("{} Jobs", self.jobs.len())
        };
        let table = Table::new(data_rows, widths.iter().copied())
            .header(header)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(if focused {
                        BorderType::Double
                    } else {
                        BorderType::Rounded
                    })
                    .title(caption)
                    .border_style(Style::default().fg(if focused {
                        THEME.accent_table
                    } else {
                        THEME.dim_border
                    })),
            )
            .row_highlight_style(
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .bg(THEME.row_highlight_bg),
            )
            .highlight_symbol(" \u{25b8} ");

        frame.render_stateful_widget(table, area, &mut self.tbl_state);

        // Table cells cannot span columns. Draw summaries across the row
        // after Table has scrolled the selection into view and styled it.
        if self.grouped && area.width > 5 && area.height > 3 {
            let start = self.tbl_state.offset();
            for (y, row) in (area.y + 2..area.bottom() - 1).zip(self.rows.iter().skip(start)) {
                if let JobRow::Array(array) = row {
                    let line = Rect::new(area.x + 4, y, area.width - 5, 1);
                    frame.render_widget(Paragraph::new(array.label(line.width)), line);
                }
            }
        }
    }

    pub fn focused_job(&self) -> Option<&Job> {
        match self.rows.get(self.tbl_state.selected()?)? {
            JobRow::Job(i) => self.jobs.get(*i),
            JobRow::Array(_) => None,
        }
    }

    pub fn marked_job_ids(&self) -> Vec<String> {
        self.marked
            .iter()
            .filter_map(|&i| self.rows.get(i))
            .map(|row| row.key(&self.jobs).0.to_owned())
            .collect()
    }

    /// Full IDs and the label for the clipboard notice. A grouped row
    /// contributes its parent ID, while an expanded task keeps its suffix.
    pub(crate) fn clipboard_ids(&self) -> Option<(String, &'static str)> {
        let focused = self.tbl_state.selected();
        let indices = if self.marked.is_empty() {
            focused.as_slice()
        } else {
            &self.marked
        };
        let mut ids = String::new();
        let mut has_parent = false;
        for &i in indices {
            let (id, parent) = self.rows.get(i)?.key(&self.jobs);
            if !ids.is_empty() {
                ids.push(',');
            }
            ids.push_str(id);
            has_parent |= parent;
        }
        let label = match (indices.len(), has_parent) {
            (0, _) => return None,
            (1, false) => "Job ID",
            (1, true) => "Array parent ID",
            (_, false) => "Job IDs",
            (_, true) => "Job IDs (including array parent IDs)",
        };
        Some((ids, label))
    }

    pub(crate) fn cancel_targets(&self) -> CancelTargets {
        if self.marked.is_empty()
            && let Some(i) = self.tbl_state.selected()
            && let Some(JobRow::Array(array)) = self.rows.get(i)
        {
            return CancelTargets {
                ids: vec![array.id.clone()],
                arrays: 1,
            };
        }
        CancelTargets {
            ids: self.marked_job_ids(),
            arrays: self
                .marked
                .iter()
                .filter(|&&i| matches!(self.rows.get(i), Some(JobRow::Array(_))))
                .count(),
        }
    }
}

fn display_id(id: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let len = id.chars().count();
    if len <= width {
        return id.to_owned();
    }
    // The final digits distinguish tasks with the same array parent.
    std::iter::once('…')
        .chain(id.chars().skip(len - width + 1))
        .collect()
}

fn state_color(theme: &Theme, s: JobState) -> Color {
    match s {
        JobState::Pending | JobState::Configuring | JobState::Requeued => theme.pending,
        JobState::Running | JobState::Completing | JobState::StageOut => theme.running,
        JobState::Completed => theme.completed,
        JobState::Failed
        | JobState::Timeout
        | JobState::Deadline
        | JobState::NodeFail
        | JobState::BootFail
        | JobState::OutOfMemory => theme.error,
        JobState::Cancelled | JobState::Preempted => theme.cancelled,
        JobState::Suspended => theme.suspended,
        JobState::Unknown => theme.unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str) -> Job {
        Job {
            job_id: id.into(),
            ..Job::default()
        }
    }

    #[test]
    fn clipboard_ids_fall_back_to_focus_without_marking_a_job_for_cancellation() {
        let mut table = JobTable::new();
        assert_eq!(table.clipboard_ids(), None);
        table.set_jobs(vec![job("123"), job("456")]);
        table.advance();
        assert_eq!(table.clipboard_ids(), Some(("456".into(), "Job ID")));
        assert!(table.cancel_targets().ids.is_empty());
    }

    #[test]
    fn clipboard_ids_keep_full_task_ids_in_mark_order_over_focus() {
        let mut table = JobTable::new();
        table.set_jobs(vec![job("7654321_102"), job("42"), job("7654321_[1-9,11]")]);
        assert_eq!(
            table.clipboard_ids(),
            Some(("7654321_102".into(), "Job ID"))
        );
        table.retreat();
        table.flip_selection();
        table.advance();
        table.flip_selection();
        table.advance();
        assert_eq!(
            table.clipboard_ids(),
            Some(("7654321_[1-9,11],7654321_102".into(), "Job IDs"))
        );
    }

    #[test]
    fn clipboard_ids_identify_array_parents_for_focused_and_marked_groups() {
        let mut table = JobTable::new();
        table.set_jobs(vec![job("15_1"), job("15_2"), job("16")]);
        table.toggle_arrays().unwrap();
        assert_eq!(
            table.clipboard_ids(),
            Some(("15".into(), "Array parent ID"))
        );
        table.mark_all();
        assert_eq!(
            table.clipboard_ids(),
            Some(("15,16".into(), "Job IDs (including array parent IDs)"))
        );
    }

    #[test]
    fn default_table_distinguishes_array_tasks_without_changing_targets() {
        use crate::views::{chrome::build_frame, widget_selector::VisibleWidgets};
        use ratatui::{Terminal, backend::TestBackend};

        let ids = ["7654321_10", "7654321_100", "7654321_101", "7654321_102"];
        let mut table = JobTable::new();
        table.set_jobs(ids.map(job).into());
        table.mark_all();
        for width in [80, 120] {
            let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
            terminal
                .draw(|frame| {
                    let area = build_frame(frame, &VisibleWidgets::default()).table;
                    table.render(frame, area, &JobField::defaults(), &[], true);
                    let buf = frame.buffer_mut();
                    for (i, id) in ids.iter().enumerate() {
                        let y = area.y + 2 + i as u16;
                        let row = (area.x..area.right())
                            .map(|x| buf[(x, y)].symbol())
                            .collect::<String>();
                        assert!(
                            row.split_whitespace().any(|cell| cell == *id),
                            "{width}: {row}"
                        );
                    }
                })
                .unwrap();
            assert_eq!(table.marked_job_ids(), ids);
        }
    }

    #[test]
    fn clipped_id_keeps_the_task_suffix_and_the_full_focused_target() {
        use ratatui::{Terminal, backend::TestBackend};

        let id = "7654321_102";
        let mut table = JobTable::new();
        table.set_jobs(vec![job(id)]);
        table.mark_all();
        let mut terminal = Terminal::new(TestBackend::new(30, 4)).unwrap();
        terminal
            .draw(|f| table.render(f, f.area(), &JobField::defaults(), &[], true))
            .unwrap();
        let buf = terminal.backend().buffer();
        let row = (0..30).map(|x| buf[(x, 2)].symbol()).collect::<String>();
        assert!(row.contains('…') && row.contains("_102 "), "{row}");
        assert_eq!(table.focused_job().unwrap().job_id, id);
        assert_eq!(table.cancel_targets().ids, [id]);
    }

    #[test]
    fn long_array_range_preserves_the_other_default_fields() {
        use ratatui::{Terminal, backend::TestBackend};

        let mut table = JobTable::new();
        table.set_jobs(vec![Job {
            name: "train".into(),
            state: JobState::OutOfMemory,
            time: "123-12:34:56".into(),
            user: "alice".into(),
            ..job("7654321_[101-199%10]")
        }]);
        let mut terminal = Terminal::new(TestBackend::new(60, 4)).unwrap();
        terminal
            .draw(|f| table.render(f, f.area(), &JobField::defaults(), &[], true))
            .unwrap();
        let buf = terminal.backend().buffer();
        let row = (0..60).map(|x| buf[(x, 2)].symbol()).collect::<String>();
        assert!(row.contains('…') && row.contains("199%10]"), "{row}");
        assert!(
            row.contains("train OUT_OF_MEMORY 123-12:34:56 alice"),
            "{row}"
        );
    }

    #[test]
    fn range_changes_follow_the_parent_only_for_the_cursor() {
        let mut table = JobTable::new();
        table.set_jobs(vec![job("45_[1-5]"), job("40")]);
        table.flip_selection();
        table.set_jobs(vec![job("40"), job("45_[2-5]"), job("45_1")]);
        assert!(table.marked.is_empty());
        assert_eq!(table.focused_job().unwrap().job_id, "45_[2-5]");
        table.toggle_arrays().unwrap();
        assert_eq!(table.cancel_targets().ids, ["45"]);
        table.flip_selection();
        table.set_jobs(vec![job("45_1"), job("40"), job("45_[3-5]")]);
        assert_eq!(table.marked_job_ids(), ["45"]);
        assert_eq!(table.tbl_state.selected(), Some(0));
        assert!(table.toggle_arrays().is_err());
        table.set_jobs(vec![job("45")]);
        assert!(table.marked.is_empty());
        assert!(table.cancel_targets().ids.is_empty());
    }

    #[test]
    fn mark_all_targets_each_parent_once_and_keeps_plain_jobs_in_queue_order() {
        let mut table = JobTable::new();
        let mut jobs = (0..5000)
            .map(|i| job(&format!("15_{i}")))
            .collect::<Vec<_>>();
        jobs.insert(1, job("16"));
        jobs.insert(2, job("17+1"));
        jobs.insert(3, job("18_0"));
        table.set_jobs(jobs);
        table.advance();
        table.flip_selection();
        table.toggle_arrays().unwrap();
        assert_eq!(table.marked_job_ids(), ["16"]);
        table.retreat();
        assert_eq!(table.cancel_targets().ids, ["16"]);
        table.mark_all();
        assert!(table.everything_marked());
        let targets = table.cancel_targets();
        assert_eq!(targets.ids, ["15", "16", "17+1", "18"]);
        assert_eq!(targets.arrays, 2);
        table.unmark_all();
        table.toggle_arrays().unwrap();
        assert_eq!(table.focused_job().unwrap().job_id, "15_0");
    }

    #[test]
    fn array_summary_fits_the_default_table_after_scrolling() {
        use crate::backend::query::{FIELD_SEP, decode_squeue_output};
        use ratatui::{Terminal, backend::TestBackend};

        let raw = "9|RUNNING\n7654321_7|RUNNING\n7654321_[8-107]|PENDING\n7654321_6|OUT_OF_MEMORY";
        let mut table = JobTable::new();
        table.set_jobs(decode_squeue_output(
            &raw.replace('|', FIELD_SEP),
            &["%i", "%T"].join(FIELD_SEP),
        ));
        table.toggle_arrays().unwrap();
        table.advance();
        let mut terminal = Terminal::new(TestBackend::new(60, 4)).unwrap();
        terminal
            .draw(|f| table.render(f, f.area(), &JobField::defaults(), &[], true))
            .unwrap();
        let buf = terminal.backend().buffer();
        let line = (0..60).map(|x| buf[(x, 2)].symbol()).collect::<String>();
        assert!(
            line.contains("7654321  102 tasks  1 R / 100 PD / 1 OOM"),
            "{line}"
        );
    }

    #[test]
    fn limit_and_left_show_full_durations_or_dashes() {
        use crate::backend::query::{FIELD_SEP, decode_squeue_output};
        use ratatui::{Terminal, backend::TestBackend};

        let mut table = JobTable::new();
        let fmt = ["%M", "%l", "%L"].join(FIELD_SEP);
        let raw = "4:32:10|12-00:00:00|11-19:27:50\n0:00|UNLIMITED|NOT_SET".replace('|', FIELD_SEP);
        table.set_jobs(decode_squeue_output(&raw, &fmt));
        let visible = [JobField::Time, JobField::TimeLimit, JobField::TimeLeft];
        let mut terminal = Terminal::new(TestBackend::new(120, 6)).unwrap();
        terminal
            .draw(|f| table.render(f, f.area(), &visible, &[], true))
            .unwrap();
        let buf = terminal.backend().buffer();
        let row = |y: u16| {
            (1..buf.area.width - 1)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(row(1), "Time Limit Left");
        assert!(row(2).ends_with("4:32:10 12-00:00:00 11-19:27:50"));
        assert_eq!(row(3), "0:00 - -");
    }

    #[test]
    fn gpu_shows_the_model_and_count_or_a_dash() {
        use ratatui::{Terminal, backend::TestBackend};

        let mut table = JobTable::new();
        table.set_jobs(vec![
            Job {
                gres: Some("gres:gpu:a100:2".into()),
                ..Job::default()
            },
            Job::default(),
        ]);
        let mut visible = JobField::defaults();
        visible.push(JobField::Gres);
        let mut terminal = Terminal::new(TestBackend::new(120, 6)).unwrap();
        terminal
            .draw(|f| table.render(f, f.area(), &visible, &[], true))
            .unwrap();
        let buf = terminal.backend().buffer();
        let gpu = (0..buf.area.width)
            .find(|&x| buf[(x, 1)].symbol() == "G")
            .unwrap();
        let cell = |y: u16| {
            (gpu..buf.area.width - 1)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        };
        assert_eq!(cell(1).trim_end(), "GPU");
        assert_eq!(cell(2).trim_end(), "gres:gpu:a100:2");
        assert_eq!(cell(3).trim_end(), "-");
    }

    #[test]
    fn job_colors_distinguish_suspended_and_unknown_states() {
        use JobState::*;

        let theme = Theme::colored();
        let state_color = |s| state_color(&theme, s);
        assert_eq!(state_color(Configuring), state_color(Pending));
        assert_eq!(state_color(Requeued), state_color(Pending));
        assert_eq!(state_color(StageOut), state_color(Completing));
        assert_eq!(state_color(Deadline), state_color(Timeout));
        assert_eq!(state_color(OutOfMemory), state_color(Failed));
        assert_eq!(state_color(Preempted), state_color(Cancelled));
        for state in JobState::all_known() {
            assert_ne!(state_color(state), state_color(Unknown), "{state}");
            if state != Suspended {
                assert_ne!(state_color(state), state_color(Suspended), "{state}");
            }
        }
    }

    #[test]
    fn refresh_tracks_marks_and_cursor_by_job_id() {
        let mut table = JobTable::new();
        table.set_jobs(vec![job("1"), job("2"), job("3"), job("4")]);
        table.mark_all();
        table.advance();
        table.flip_selection();
        table.advance();

        table.set_jobs(vec![job("5"), job("3"), job("2"), job("1")]);

        assert_eq!(table.marked_job_ids(), ["3", "1"]);
        assert_eq!(table.tbl_state.selected(), Some(1));
    }

    #[test]
    fn a_vanished_job_leaves_the_cursor_on_its_row_but_no_mark() {
        let mut table = JobTable::new();
        table.set_jobs(vec![job("1"), job("2"), job("3")]);
        table.advance();
        table.flip_selection();

        table.set_jobs(vec![job("1"), job("3")]);
        assert_eq!(table.focused_job().unwrap().job_id, "3");
        assert!(table.marked.is_empty());

        table.set_jobs(vec![job("1")]);
        assert_eq!(table.focused_job().unwrap().job_id, "1");
        table.set_jobs(vec![]);
        assert_eq!(table.tbl_state.selected(), None);
        table.set_jobs(vec![job("4")]);
        assert_eq!(table.focused_job().unwrap().job_id, "4");
    }
}
