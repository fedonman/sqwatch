use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use regex::Regex;
use unicode_segmentation::UnicodeSegmentation;

use crate::backend::{
    JobState,
    query::{QueryParams, UserFilter, parse_account},
};

use super::theme::THEME;

/// Width of the sidebar when open.
pub const SIDEBAR_WIDTH: u16 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterTreeAction {
    Noop,
    Applied,
}

/// Identifies which section + item the cursor is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    States,
    Nodes,
    Partitions,
    QoS,
}

const SECTION_ORDER: [Section; 4] = [
    Section::States,
    Section::Nodes,
    Section::Partitions,
    Section::QoS,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Text(usize),
    SectionItem,
}

#[derive(Clone, Copy)]
enum TextField {
    User,
    Name,
    Account,
    JobId,
}

impl TextField {
    fn parse(self, value: &str) -> Result<Option<&str>, &'static str> {
        match self {
            Self::Account => parse_account(value),
            Self::User | Self::Name | Self::JobId => {
                if value.is_empty() {
                    return Ok(None);
                }
                Regex::new(value).map_err(|_| "Invalid regex")?;
                Ok(Some(value))
            }
        }
    }
}

struct TextInput {
    field: TextField,
    value: String,
    /// UTF-8 byte offset of the insertion point.
    cursor: usize,
    invalid: bool,
}

impl TextInput {
    fn new(field: TextField, value: Option<&str>) -> Self {
        let value = value.unwrap_or_default();
        Self {
            field,
            value: value.to_owned(),
            cursor: value.len(),
            invalid: field.parse(value).is_err(),
        }
    }

    fn title(&self) -> &'static str {
        match self.field {
            TextField::User => match UserFilter::parse(&self.value) {
                UserFilter::All => "Username (all)",
                UserFilter::Exact(_) => "Username (exact)",
                UserFilter::Regex(_) if self.invalid => "Username",
                UserFilter::Regex(_) => "Username (regex)",
            },
            TextField::Name => "Job Name",
            TextField::Account => "Account",
            TextField::JobId => "Job ID",
        }
    }

    fn edit(&mut self, key: KeyEvent) {
        let (before, after) = self.value.split_at(self.cursor);
        let prev = before
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = self.cursor + after.graphemes(true).next().map_or(0, str::len);
        let destination = match key.code {
            KeyCode::Left => Some(prev),
            KeyCode::Right => Some(next),
            KeyCode::Home => Some(0),
            KeyCode::End => Some(self.value.len()),
            _ => None,
        };
        if let Some(position) = destination {
            self.cursor = position;
            return;
        }

        match (key.modifiers, key.code) {
            (_, KeyCode::Backspace) => {
                self.value.replace_range(prev..self.cursor, "");
                self.cursor = prev;
            }
            (_, KeyCode::Delete) => self.value.replace_range(self.cursor..next, ""),
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => {
                self.value.clear();
                self.cursor = 0;
            }
            (KeyModifiers::CONTROL, KeyCode::Char('w')) => {
                let start = before
                    .trim_end()
                    .trim_end_matches(|c: char| !c.is_whitespace())
                    .len();
                self.value.replace_range(start..self.cursor, "");
                self.cursor = start;
            }
            (KeyModifiers::NONE | KeyModifiers::SHIFT, KeyCode::Char(ch)) => {
                self.value.insert(self.cursor, ch);
                self.cursor += ch.len_utf8();
            }
            _ => return,
        }
        self.invalid = self.field.parse(&self.value).is_err();
    }

    /// Keep the character under the cursor (or a blank at the end) in view.
    fn visible(&self, width: usize) -> (&str, u16) {
        let (before, after) = self.value.split_at(self.cursor);
        let current = after.graphemes(true).next().unwrap_or(" ");
        let available = width.saturating_sub(Span::raw(current).width().max(1));
        let mut start = self.cursor;
        let mut x = 0;
        for (i, grapheme) in before.grapheme_indices(true).rev() {
            let columns = Span::raw(grapheme).width();
            if x + columns > available {
                break;
            }
            x += columns;
            start = i;
        }
        (&self.value[start..], x as u16)
    }
}

pub struct FilterTree {
    pub open: bool,
    focus: Focus,
    /// Index into SECTION_ORDER
    section_idx: usize,
    /// Cursor within the current section's item list
    item_idx: usize,
    // Text input state
    inputs: [TextInput; 4],
    pub editing: bool,
}

impl Default for FilterTree {
    fn default() -> Self {
        Self::new()
    }
}

impl FilterTree {
    pub fn new() -> Self {
        Self {
            open: false,
            focus: Focus::Text(0),
            section_idx: 0,
            item_idx: 0,
            inputs: Self::text_inputs(&QueryParams::default()),
            editing: false,
        }
    }

    fn text_inputs(params: &QueryParams) -> [TextInput; 4] {
        [
            TextInput::new(TextField::User, params.user.as_deref()),
            TextInput::new(TextField::Name, params.name_pattern.as_deref()),
            TextInput::new(TextField::Account, params.account.as_deref()),
            TextInput::new(TextField::JobId, params.job_id_pattern.as_deref()),
        ]
    }

    /// Sync text inputs from params (call when opening sidebar).
    pub fn sync_from_params(&mut self, params: &QueryParams) {
        self.inputs = Self::text_inputs(params);
    }

    pub fn is_editing(&self) -> bool {
        self.editing
    }

    fn section_len(
        &self,
        sec: Section,
        known_states: &[JobState],
        known_partitions: &[String],
        known_qos: &[String],
        known_nodes: &[String],
    ) -> usize {
        match sec {
            Section::States => known_states.len(),
            Section::Nodes => known_nodes.len(),
            Section::Partitions => known_partitions.len(),
            Section::QoS => known_qos.len(),
        }
    }

    fn current_section_len(
        &self,
        known_states: &[JobState],
        known_partitions: &[String],
        known_qos: &[String],
        known_nodes: &[String],
    ) -> usize {
        self.section_len(
            SECTION_ORDER[self.section_idx],
            known_states,
            known_partitions,
            known_qos,
            known_nodes,
        )
    }

    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        params: &mut QueryParams,
        known_states: &[JobState],
        known_partitions: &[String],
        known_qos: &[String],
        known_nodes: &[String],
    ) -> FilterTreeAction {
        if self.editing {
            return self.on_text_input(key, params);
        }

        match key.code {
            KeyCode::Up => {
                match self.focus {
                    Focus::Text(i) => self.focus = Focus::Text(i.saturating_sub(1)),
                    Focus::SectionItem => {
                        if self.item_idx > 0 {
                            self.item_idx -= 1;
                        } else if self.section_idx > 0 {
                            self.section_idx -= 1;
                            let len = self.current_section_len(
                                known_states,
                                known_partitions,
                                known_qos,
                                known_nodes,
                            );
                            self.item_idx = len.saturating_sub(1);
                        } else {
                            self.focus = Focus::Text(self.inputs.len() - 1);
                        }
                    }
                }
                FilterTreeAction::Noop
            }
            KeyCode::Down => {
                match self.focus {
                    Focus::Text(i) if i + 1 < self.inputs.len() => self.focus = Focus::Text(i + 1),
                    Focus::Text(_) => {
                        self.focus = Focus::SectionItem;
                        self.section_idx = 0;
                        self.item_idx = 0;
                    }
                    Focus::SectionItem => {
                        let len = self.current_section_len(
                            known_states,
                            known_partitions,
                            known_qos,
                            known_nodes,
                        );
                        if self.item_idx + 1 < len {
                            self.item_idx += 1;
                        } else if self.section_idx + 1 < SECTION_ORDER.len() {
                            self.section_idx += 1;
                            self.item_idx = 0;
                        }
                    }
                }
                FilterTreeAction::Noop
            }
            KeyCode::Enter => match self.focus {
                Focus::Text(_) => {
                    self.editing = true;
                    FilterTreeAction::Noop
                }
                Focus::SectionItem => self.toggle_current(
                    params,
                    known_states,
                    known_partitions,
                    known_qos,
                    known_nodes,
                ),
            },
            KeyCode::Char(' ') => {
                if self.focus == Focus::SectionItem {
                    self.toggle_current(
                        params,
                        known_states,
                        known_partitions,
                        known_qos,
                        known_nodes,
                    )
                } else {
                    FilterTreeAction::Noop
                }
            }
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                params.statuses.clear();
                params.partitions.clear();
                params.qos.clear();
                params.nodes.clear();
                params.user = None;
                params.name_pattern = None;
                params.account = None;
                params.job_id_pattern = None;
                self.sync_from_params(params);
                FilterTreeAction::Applied
            }
            _ => FilterTreeAction::Noop,
        }
    }

    /// Keep an invalid edit open for correction without changing the active filter.
    pub(crate) fn commit_edit(&mut self, params: &mut QueryParams) -> Result<(), &'static str> {
        let Focus::Text(i) = self.focus else {
            return Err("No field selected");
        };
        let input = &mut self.inputs[i];
        let value = input.field.parse(&input.value)?.map(str::to_owned);
        if value.as_deref().unwrap_or_default() != input.value {
            *input = TextInput::new(input.field, value.as_deref());
        }
        match input.field {
            TextField::User => params.user = value,
            TextField::Name => params.name_pattern = value,
            TextField::Account => params.account = value,
            TextField::JobId => params.job_id_pattern = value,
        }
        self.editing = false;
        Ok(())
    }

    fn on_text_input(&mut self, key: KeyEvent, params: &mut QueryParams) -> FilterTreeAction {
        match key.code {
            KeyCode::Enter => {
                if self.commit_edit(params).is_ok() {
                    return FilterTreeAction::Applied;
                }
            }
            KeyCode::Esc => {
                self.sync_from_params(params);
                self.editing = false;
            }
            _ => {
                if let Focus::Text(i) = self.focus {
                    self.inputs[i].edit(key);
                }
            }
        }
        FilterTreeAction::Noop
    }

    fn toggle_current(
        &self,
        params: &mut QueryParams,
        known_states: &[JobState],
        known_partitions: &[String],
        known_qos: &[String],
        known_nodes: &[String],
    ) -> FilterTreeAction {
        let sec = SECTION_ORDER[self.section_idx];
        let idx = self.item_idx;

        match sec {
            Section::States => {
                if idx < known_states.len() {
                    let st = known_states[idx];
                    if params.statuses.contains(&st) {
                        params.statuses.retain(|s| s != &st);
                    } else {
                        params.statuses.push(st);
                    }
                    return FilterTreeAction::Applied;
                }
            }
            Section::Nodes => {
                if idx < known_nodes.len() {
                    let n = &known_nodes[idx];
                    if params.nodes.contains(n) {
                        params.nodes.retain(|x| x != n);
                    } else {
                        params.nodes.push(n.clone());
                    }
                    return FilterTreeAction::Applied;
                }
            }
            Section::Partitions => {
                if idx < known_partitions.len() {
                    let p = &known_partitions[idx];
                    if params.partitions.contains(p) {
                        params.partitions.retain(|x| x != p);
                    } else {
                        params.partitions.push(p.clone());
                    }
                    return FilterTreeAction::Applied;
                }
            }
            Section::QoS => {
                if idx < known_qos.len() {
                    let q = &known_qos[idx];
                    if params.qos.contains(q) {
                        params.qos.retain(|x| x != q);
                    } else {
                        params.qos.push(q.clone());
                    }
                    return FilterTreeAction::Applied;
                }
            }
        }
        FilterTreeAction::Noop
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        frame: &mut Frame,
        area: Rect,
        focused: bool,
        params: &QueryParams,
        known_states: &[JobState],
        known_partitions: &[String],
        known_qos: &[String],
        known_nodes: &[String],
    ) {
        let border_color = if focused {
            THEME.accent_sidebar
        } else {
            THEME.dim_border
        };
        let block = Block::default()
            .title(" Filters ")
            .borders(Borders::ALL)
            .border_type(if focused {
                BorderType::Double
            } else {
                BorderType::Rounded
            })
            .border_style(Style::default().fg(border_color));

        let inner = block.inner(area);
        frame.render_widget(block, area);

        if inner.height < 4 || inner.width < 4 {
            return;
        }

        // Scroll the text fields on short terminals, leaving space for the checkboxes.
        let capacity = usize::from((inner.height - 1) / 3);
        let end = match self.focus {
            Focus::Text(i) => i + 1,
            Focus::SectionItem => self.inputs.len(),
        };
        let start = end.saturating_sub(capacity);
        let mut list_area = inner;
        for (i, input) in self.inputs.iter().enumerate().skip(start).take(capacity) {
            self.render_input_block(
                frame,
                Rect {
                    height: 3,
                    ..list_area
                },
                input,
                focused && self.focus == Focus::Text(i),
            );
            list_area.y += 3;
            list_area.height -= 3;
        }

        // ── Section items in the remaining space ──
        let mut lines: Vec<Line> = Vec::new();
        let mut cursor_line = 0;
        for (si, sec) in SECTION_ORDER.iter().enumerate() {
            let header = match sec {
                Section::States if params.statuses.is_empty() => "States (all)",
                Section::States => "States",
                Section::Nodes => "Nodes",
                Section::Partitions => "Partitions",
                Section::QoS => "QoS",
            };
            let count = self.checked_count(*sec, params);
            let header_text = if count > 0 {
                format!("\u{25bc} {} ({})", header, count)
            } else {
                format!("\u{25bc} {}", header)
            };
            lines.push(Line::from(Span::styled(
                header_text,
                Style::default()
                    .fg(THEME.heading)
                    .add_modifier(Modifier::BOLD),
            )));

            let items = self.section_items_checked(
                *sec,
                params,
                known_states,
                known_partitions,
                known_qos,
                known_nodes,
            );
            for (ii, (label, checked)) in items.iter().enumerate() {
                let is_cursor = self.focus == Focus::SectionItem
                    && si == self.section_idx
                    && ii == self.item_idx;
                let mark = if *checked { "\u{25c6}" } else { "\u{25c7}" };
                let color = if *checked {
                    THEME.checked
                } else {
                    THEME.unchecked
                };

                let mut style = Style::default().fg(color);
                if focused && is_cursor {
                    style = style.fg(THEME.highlight).add_modifier(Modifier::BOLD);
                }

                // Keep the entire name visible, including suffixes that distinguish
                // similar QoS names. Continuation rows belong to the same checkbox.
                let mut text = format!("  {mark} ");
                let width = usize::from(list_area.width);
                if label.len() <= width - 4 {
                    text.push_str(label);
                } else {
                    let mut used = 4;
                    for grapheme in label.graphemes(true) {
                        let columns = Span::raw(grapheme).width();
                        if used + columns > width {
                            lines.push(Line::styled(text, style));
                            text = "  ".into();
                            used = 2;
                        }
                        text.push_str(grapheme);
                        used += columns;
                    }
                }
                if is_cursor {
                    cursor_line = lines.len();
                }
                lines.push(Line::styled(text, style));
            }
        }

        let scroll = (cursor_line + 1).saturating_sub(usize::from(list_area.height));
        let widget = Paragraph::new(lines).scroll((scroll as u16, 0));
        frame.render_widget(widget, list_area);
    }

    fn render_input_block(
        &self,
        frame: &mut Frame,
        area: Rect,
        input: &TextInput,
        is_focused: bool,
    ) {
        let border_color = if input.invalid {
            THEME.error
        } else if is_focused {
            THEME.accent_sidebar
        } else {
            THEME.dim_border
        };

        let title = input.title();
        let title = if input.invalid && !THEME.colors {
            format!(" {title} (invalid) ")
        } else {
            format!(" {title} ")
        };
        let blk = Block::default()
            .title(title)
            .borders(Borders::ALL)
            .border_type(if is_focused && !THEME.colors {
                BorderType::Double
            } else {
                BorderType::Rounded
            })
            .border_style(Style::default().fg(border_color));

        let text_color = if is_focused {
            THEME.highlight
        } else if !input.value.is_empty() {
            THEME.input
        } else {
            THEME.unchecked
        };

        let inner = blk.inner(area);
        let widget = if is_focused && self.editing {
            let (display, x) = input.visible(inner.width.into());
            frame.set_cursor_position(Position::new(inner.x + x, inner.y));
            Paragraph::new(display)
        } else {
            Paragraph::new(truncate(&input.value, inner.width.into()))
        };
        let widget = widget.style(Style::default().fg(text_color)).block(blk);
        frame.render_widget(widget, area);
    }

    fn section_items_checked(
        &self,
        sec: Section,
        params: &QueryParams,
        known_states: &[JobState],
        known_partitions: &[String],
        known_qos: &[String],
        known_nodes: &[String],
    ) -> Vec<(String, bool)> {
        match sec {
            Section::States => known_states
                .iter()
                .map(|st| (st.to_string(), params.statuses.contains(st)))
                .collect(),
            Section::Nodes => known_nodes
                .iter()
                .map(|n| (n.clone(), params.nodes.contains(n)))
                .collect(),
            Section::Partitions => known_partitions
                .iter()
                .map(|p| (p.clone(), params.partitions.contains(p)))
                .collect(),
            Section::QoS => known_qos
                .iter()
                .map(|q| (q.clone(), params.qos.contains(q)))
                .collect(),
        }
    }

    fn checked_count(&self, sec: Section, params: &QueryParams) -> usize {
        match sec {
            Section::States => params.statuses.len(),
            Section::Nodes => params.nodes.len(),
            Section::Partitions => params.partitions.len(),
            Section::QoS => params.qos.len(),
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else if max > 3 {
        let mut truncated: String = s.chars().take(max - 3).collect();
        truncated.push_str("...");
        truncated
    } else {
        s.chars().take(max).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn press(tree: &mut FilterTree, params: &mut QueryParams, code: KeyCode) -> FilterTreeAction {
        tree.handle_key(KeyEvent::from(code), params, &[], &[], &[], &[])
    }

    #[test]
    fn long_qos_names_show_their_distinguishing_suffixes() {
        let qos = [
            "research_group_long_gpu".into(),
            "research_group_long_cpu".into(),
        ];
        let mut tree = FilterTree::new();
        tree.focus = Focus::SectionItem;
        tree.section_idx = SECTION_ORDER
            .iter()
            .position(|s| *s == Section::QoS)
            .unwrap();
        tree.item_idx = 1;
        let mut params = QueryParams::default();
        tree.handle_key(Enter.into(), &mut params, &[], &[], &qos, &[]);
        assert_eq!(params.qos, [qos[1].clone()]);

        let mut terminal = Terminal::new(TestBackend::new(SIDEBAR_WIDTH, 18)).unwrap();
        let frame = terminal
            .draw(|frame| {
                tree.render(frame, frame.area(), true, &params, &[], &[], &qos, &[]);
            })
            .unwrap();
        let screen: String = frame
            .buffer
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(
            screen.contains("_gpu") && screen.contains("_cpu"),
            "{screen}"
        );
    }

    #[test]
    fn edit_both_patterns_and_keep_their_cursors_separate() {
        let mut params = QueryParams {
            user: Some("Josxé".into()),
            name_pattern: Some("界test".into()),
            ..QueryParams::default()
        };
        let mut tree = FilterTree::new();
        tree.sync_from_params(&params);
        for key in [Enter, Left, Backspace, Enter] {
            press(&mut tree, &mut params, key);
        }
        assert_eq!(params.user.as_deref(), Some("José"));
        for key in [
            Down,
            Enter,
            Home,
            Right,
            Delete,
            Char('T'),
            End,
            Char('$'),
            Enter,
        ] {
            press(&mut tree, &mut params, key);
        }
        assert_eq!(params.name_pattern.as_deref(), Some("界Test$"));
        for key in [Up, Enter, Char('[')] {
            press(&mut tree, &mut params, key);
        }
        assert!(tree.inputs[0].invalid);
        assert_eq!(tree.inputs[0].value, "Jos[é");
        assert_eq!(press(&mut tree, &mut params, Enter), FilterTreeAction::Noop);
        assert!(tree.is_editing());
        assert_eq!(params.user.as_deref(), Some("José"));
        assert_eq!(press(&mut tree, &mut params, Esc), FilterTreeAction::Noop);
        assert_eq!(tree.inputs[0].value, "José");
        assert!(!tree.inputs[0].invalid);
        assert_eq!(tree.inputs[0].cursor, "José".len());
    }

    #[test]
    fn shortcuts_never_insert_letters() {
        let mut input = TextInput::new(TextField::Name, Some("one café  !"));
        input.edit(KeyCode::Left.into());
        for modifier in [
            KeyModifiers::CONTROL,
            KeyModifiers::ALT,
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ] {
            input.edit(KeyEvent::new(KeyCode::Char('r'), modifier));
        }
        assert_eq!(input.value, "one café  !");
        input.edit(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL));
        assert_eq!(input.value, "one !");
        input.edit(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT));
        assert_eq!(input.value, "one A!");
        input.edit(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        assert!(input.value.is_empty());
        assert_eq!(input.cursor, 0);
    }

    #[test]
    fn movement_and_deletion_stop_at_grapheme_boundaries() {
        let mut input = TextInput::new(TextField::Name, Some("e\u{301}界"));
        for key in [Right, Delete, Home, Left, Backspace, Right, Backspace] {
            input.edit(key.into());
        }
        assert_eq!(input.value, "界");
        input.edit(Delete.into());
        assert!(input.value.is_empty());
        assert_eq!(input.cursor, 0);
    }

    #[test]
    fn cursor_tracks_display_columns_and_scrolls_with_long_patterns() {
        let mut params = QueryParams {
            user: Some("José".into()),
            name_pattern: Some("abcdef界x".into()),
            ..QueryParams::default()
        };
        let mut tree = FilterTree::new();
        tree.sync_from_params(&params);
        // The sidebar and field borders leave six columns for text.
        let mut terminal = Terminal::new(TestBackend::new(10, 10)).unwrap();
        let mut draw = |key| {
            press(&mut tree, &mut params, key);
            let frame = terminal
                .draw(|frame| {
                    tree.render(frame, frame.area(), true, &params, &[], &[], &[], &[]);
                })
                .unwrap();
            let y = if tree.focus == Focus::Text(0) { 2 } else { 5 };
            let row = (2..8)
                .map(|x| frame.buffer[(x, y)].symbol())
                .collect::<String>();
            let pos = terminal.get_cursor_position().unwrap();
            (pos, row)
        };
        assert_eq!(draw(Enter), (Position::new(6, 2), "José  ".into()));
        draw(Enter);
        draw(Down);
        assert_eq!(draw(Enter), (Position::new(7, 5), "ef界 x ".into()));
        assert_eq!(draw(Left), (Position::new(7, 5), "def界 x".into()));
        assert_eq!(draw(Left), (Position::new(6, 5), "cdef界 ".into()));
        assert_eq!(draw(Home), (Position::new(2, 5), "abcdef".into()));
        draw(Enter);
        draw(Down);
        draw(Enter);
        assert_eq!(draw(Char('[')), (Position::new(3, 5), "[     ".into()));
        assert_eq!(draw(Enter).1, "[     ");
        assert_eq!(params.account.as_deref(), Some("["));
    }
}
