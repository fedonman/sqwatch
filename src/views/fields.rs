use crossterm::event::KeyModifiers;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph},
};
use serde::{Deserialize, Serialize};

use super::theme::THEME;

/// A column of the job table. `columns.json` stores the variant name, so a
/// heading can be reworded freely but renaming a variant drops it from every
/// saved layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JobField {
    Id,
    ArrayJobId,
    ArrayTaskId,
    Name,
    User,
    State,
    Partition,
    QoS,
    Nodes,
    Node,
    CPUs,
    Gres,
    Time,
    TimeLimit,
    TimeLeft,
    Memory,
    Account,
    Priority,
    WorkDir,
    SubmitTime,
    StartTime,
    EndTime,
    PendReason,
}

impl JobField {
    pub fn heading(&self) -> &'static str {
        match self {
            JobField::Id => "ID",
            JobField::ArrayJobId => "Array",
            JobField::ArrayTaskId => "Task",
            JobField::Name => "Name",
            JobField::User => "User",
            JobField::State => "State",
            JobField::Partition => "Partition",
            JobField::QoS => "QoS",
            JobField::Nodes => "Nodes",
            JobField::Node => "Node",
            JobField::CPUs => "CPUs",
            JobField::Gres => "GPU",
            JobField::Time => "Time",
            JobField::TimeLimit => "Limit",
            JobField::TimeLeft => "Left",
            JobField::Memory => "Memory",
            JobField::Account => "Account",
            JobField::Priority => "Priority",
            JobField::WorkDir => "WorkDir",
            JobField::SubmitTime => "Submit",
            JobField::StartTime => "Start",
            JobField::EndTime => "End",
            JobField::PendReason => "Reason",
        }
    }

    pub fn format_code(&self) -> &'static str {
        match self {
            JobField::Id => "%i",
            JobField::ArrayJobId => "%F",
            JobField::ArrayTaskId => "%K",
            JobField::Name => "%j",
            JobField::User => "%u",
            JobField::State => "%T",
            JobField::Partition => "%P",
            JobField::QoS => "%q",
            JobField::Nodes => "%D",
            JobField::Node => "%N",
            JobField::CPUs => "%C",
            JobField::Gres => "%b",
            JobField::Time => "%M",
            JobField::TimeLimit => "%l",
            JobField::TimeLeft => "%L",
            JobField::Memory => "%m",
            JobField::Account => "%a",
            JobField::Priority => "%Q",
            JobField::WorkDir => "%Z",
            JobField::SubmitTime => "%V",
            JobField::StartTime => "%S",
            JobField::EndTime => "%e",
            JobField::PendReason => "%r",
        }
    }

    pub(crate) fn is_sortable(&self) -> bool {
        // These codes are valid in squeue --format but rejected by --sort.
        !matches!(
            self,
            JobField::ArrayJobId
                | JobField::ArrayTaskId
                | JobField::QoS
                | JobField::Gres
                | JobField::Account
                | JobField::WorkDir
                | JobField::PendReason
        )
    }

    pub fn width_hint(&self) -> Constraint {
        // Share the space left after borders, selection marker and column gaps.
        // A wide field such as WorkDir must not crowd out the other columns.
        Constraint::Fill(match self {
            JobField::Id | JobField::Name | JobField::Partition | JobField::Priority => 10,
            JobField::ArrayJobId | JobField::ArrayTaskId => 10,
            JobField::User | JobField::QoS | JobField::Memory => 6,
            JobField::State => 13,
            JobField::Nodes => 5,
            JobField::Node | JobField::Time | JobField::TimeLimit | JobField::TimeLeft => 12,
            JobField::CPUs => 4,
            JobField::Gres | JobField::PendReason => 16,
            JobField::Account => 8,
            JobField::WorkDir => 20,
            JobField::SubmitTime | JobField::StartTime | JobField::EndTime => 19,
        })
    }

    pub fn enumerate() -> Vec<JobField> {
        vec![
            JobField::Id,
            JobField::ArrayJobId,
            JobField::ArrayTaskId,
            JobField::Name,
            JobField::User,
            JobField::State,
            JobField::Partition,
            JobField::QoS,
            JobField::Nodes,
            JobField::Node,
            JobField::CPUs,
            JobField::Gres,
            JobField::Time,
            JobField::TimeLimit,
            JobField::TimeLeft,
            JobField::Memory,
            JobField::Account,
            JobField::Priority,
            JobField::WorkDir,
            JobField::SubmitTime,
            JobField::StartTime,
            JobField::EndTime,
            JobField::PendReason,
        ]
    }

    pub fn defaults() -> Vec<JobField> {
        vec![
            JobField::Id,
            JobField::Name,
            JobField::State,
            JobField::Time,
            JobField::User,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Asc,
    Desc,
}

impl SortDirection {
    pub fn flip(&self) -> Self {
        match self {
            SortDirection::Asc => SortDirection::Desc,
            SortDirection::Desc => SortDirection::Asc,
        }
    }

    pub fn arrow(&self) -> &'static str {
        match self {
            SortDirection::Asc => "\u{25b2}",
            SortDirection::Desc => "\u{25bc}",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderedField {
    pub field: JobField,
    pub direction: SortDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldFocus {
    Pool,
    Active,
    SortList,
}

pub struct FieldSelector {
    pub focus: FieldFocus,
    pub pool_state: ListState,
    pub active_state: ListState,
    pub sort_state: ListState,
    pub pool: Vec<JobField>,
    pub active: Vec<JobField>,
    pub sort_list: Vec<OrderedField>,
    pub visible: bool,
}

impl FieldSelector {
    pub fn new(active: Vec<JobField>, sort_list: Vec<OrderedField>) -> Self {
        let mut pool = JobField::enumerate();
        pool.retain(|f| !active.contains(f));

        let mut pool_state = ListState::default();
        if !pool.is_empty() {
            pool_state.select(Some(0));
        }

        let mut active_state = ListState::default();
        if !active.is_empty() {
            active_state.select(Some(0));
        }

        let mut sort_state = ListState::default();
        if !sort_list.is_empty() {
            sort_state.select(Some(0));
        }

        Self {
            focus: FieldFocus::Active,
            pool_state,
            active_state,
            sort_state,
            pool,
            active,
            sort_list,
            visible: false,
        }
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        frame.render_widget(Clear, area);

        let outer = Block::default()
            .title(Line::from(" \u{25c6} Column Management \u{25c6} ").centered())
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(THEME.accent))
            .style(Style::default().bg(THEME.popup_bg));
        frame.render_widget(outer.clone(), area);

        let sections = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints([Constraint::Min(5), Constraint::Length(3)])
            .split(area);

        self.draw_columns(frame, sections[0]);
        self.draw_hints(frame, sections[1]);
    }

    fn draw_columns(&mut self, frame: &mut Frame, area: Rect) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(33),
                Constraint::Percentage(33),
                Constraint::Percentage(34),
            ])
            .split(area);

        let list_block = |title: &'static str, focus| {
            let focused = self.focus == focus;
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_type(if focused && !THEME.colors {
                    BorderType::Double
                } else {
                    BorderType::Rounded
                })
                .border_style(Style::default().fg(if focused {
                    THEME.accent
                } else {
                    THEME.dim_border
                }))
        };

        // Pool (available)
        let pool_block = list_block("Available Columns", FieldFocus::Pool);

        let pool_items: Vec<ListItem> = self
            .pool
            .iter()
            .map(|f| ListItem::new(f.heading()).style(Style::default().fg(THEME.label)))
            .collect();

        let pool_list = List::new(pool_items).block(pool_block).highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD)
                .fg(THEME.highlight),
        );

        frame.render_stateful_widget(pool_list, cols[0], &mut self.pool_state);

        // Active (selected)
        let active_block = list_block("Selected Columns", FieldFocus::Active);

        let active_items: Vec<ListItem> = self
            .active
            .iter()
            .map(|f| ListItem::new(f.heading()).style(Style::default().fg(THEME.label)))
            .collect();

        let active_list = List::new(active_items).block(active_block).highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD)
                .fg(THEME.highlight),
        );

        frame.render_stateful_widget(active_list, cols[1], &mut self.active_state);

        // Sort
        let sort_block = list_block("Sort Order", FieldFocus::SortList);

        let sort_items: Vec<ListItem> = self
            .sort_list
            .iter()
            .map(|of| {
                ListItem::new(format!("{} {}", of.field.heading(), of.direction.arrow()))
                    .style(Style::default().fg(THEME.label))
            })
            .collect();

        let sort_list_widget = List::new(sort_items).block(sort_block).highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD)
                .fg(THEME.highlight),
        );

        frame.render_stateful_widget(sort_list_widget, cols[2], &mut self.sort_state);
    }

    fn selected_active(&self) -> Option<JobField> {
        self.active.get(self.active_state.selected()?).copied()
    }

    fn draw_hints(&self, frame: &mut Frame, area: Rect) {
        let hint = match self.focus {
            FieldFocus::Pool => {
                "\u{2191}/\u{2193}: Navigate | \u{2190}/\u{2192}: Switch lists | Enter: Add to Selected"
            }
            FieldFocus::Active
                if self
                    .selected_active()
                    .is_some_and(|field| !field.is_sortable()) =>
            {
                "\u{2191}/\u{2193}: Navigate | \u{2190}/\u{2192}: Switch lists | Cannot sort | Del: Remove | Shift+\u{2191}/\u{2193}: Move"
            }
            FieldFocus::Active => {
                "\u{2191}/\u{2193}: Navigate | \u{2190}/\u{2192}: Switch lists | Enter: Add to Sort | Del: Remove | Shift+\u{2191}/\u{2193}: Move"
            }
            FieldFocus::SortList => {
                "\u{2191}/\u{2193}: Navigate | \u{2190}/\u{2192}: Switch lists | Enter: Toggle order | Del: Remove | Shift+\u{2191}/\u{2193}: Move"
            }
        };

        let full = format!("{} | Ctrl+R: Reset | Ctrl+S: Save | Esc: Close", hint);
        let widget = Paragraph::new(full)
            .style(Style::default().fg(THEME.dim_text))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(THEME.dim_border)),
            );
        frame.render_widget(widget, area);
    }

    pub fn handle_key(&mut self, key: crossterm::event::KeyEvent) -> FieldAction {
        use crossterm::event::KeyCode;

        match key.code {
            KeyCode::Esc => return FieldAction::Dismiss,
            KeyCode::Tab => {
                self.rotate_focus();
                return FieldAction::Noop;
            }
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return FieldAction::Save;
            }
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.reset_to_defaults();
                return FieldAction::Confirm;
            }
            KeyCode::Left => match self.focus {
                FieldFocus::Active => {
                    self.focus = FieldFocus::Pool;
                    self.ensure_selection();
                    return FieldAction::Noop;
                }
                FieldFocus::SortList => {
                    self.focus = FieldFocus::Active;
                    self.ensure_selection();
                    return FieldAction::Noop;
                }
                _ => {}
            },
            KeyCode::Right => match self.focus {
                FieldFocus::Pool => {
                    self.focus = FieldFocus::Active;
                    self.ensure_selection();
                    return FieldAction::Noop;
                }
                FieldFocus::Active => {
                    self.focus = FieldFocus::SortList;
                    self.ensure_selection();
                    return FieldAction::Noop;
                }
                _ => {}
            },
            _ => {}
        }

        match self.focus {
            FieldFocus::Pool => self.on_pool_key(key),
            FieldFocus::Active => self.on_active_key(key),
            FieldFocus::SortList => self.on_sort_key(key),
        }
    }

    fn on_pool_key(&mut self, key: crossterm::event::KeyEvent) -> FieldAction {
        use crossterm::event::KeyCode;

        match key.code {
            KeyCode::Up => {
                if let Some(cur) = self.pool_state.selected()
                    && cur > 0
                {
                    self.pool_state.select(Some(cur - 1));
                }
                FieldAction::Noop
            }
            KeyCode::Down => {
                if let Some(cur) = self.pool_state.selected()
                    && cur < self.pool.len().saturating_sub(1)
                {
                    self.pool_state.select(Some(cur + 1));
                }
                FieldAction::Noop
            }
            KeyCode::Enter => {
                if let Some(cur) = self.pool_state.selected()
                    && !self.pool.is_empty()
                    && cur < self.pool.len()
                {
                    let field = self.pool.remove(cur);
                    self.active.push(field);

                    if self.pool.is_empty() {
                        self.pool_state.select(None);
                    } else if cur >= self.pool.len() {
                        self.pool_state.select(Some(self.pool.len() - 1));
                    }

                    self.active_state.select(Some(self.active.len() - 1));
                }
                FieldAction::Confirm
            }
            _ => FieldAction::Noop,
        }
    }

    fn on_active_key(&mut self, key: crossterm::event::KeyEvent) -> FieldAction {
        use crossterm::event::KeyCode;
        use crossterm::event::KeyModifiers;

        match key.code {
            KeyCode::Up => {
                if let Some(cur) = self.active_state.selected()
                    && cur > 0
                {
                    if key.modifiers.contains(KeyModifiers::SHIFT) {
                        self.active.swap(cur, cur - 1);
                        self.active_state.select(Some(cur - 1));
                        return FieldAction::Confirm;
                    }
                    self.active_state.select(Some(cur - 1));
                }
                FieldAction::Noop
            }
            KeyCode::Down => {
                if let Some(cur) = self.active_state.selected()
                    && cur < self.active.len().saturating_sub(1)
                {
                    if key.modifiers.contains(KeyModifiers::SHIFT) {
                        self.active.swap(cur, cur + 1);
                        self.active_state.select(Some(cur + 1));
                        return FieldAction::Confirm;
                    }
                    self.active_state.select(Some(cur + 1));
                }
                FieldAction::Noop
            }
            KeyCode::Enter => {
                if let Some(field) = self.selected_active() {
                    if !field.is_sortable() {
                        return FieldAction::Noop;
                    }
                    let already_sorting = self.sort_list.iter().any(|of| of.field == field);
                    if !already_sorting {
                        self.sort_list.push(OrderedField {
                            field,
                            direction: SortDirection::Asc,
                        });
                        self.sort_state.select(Some(self.sort_list.len() - 1));
                    }
                }
                FieldAction::Confirm
            }
            KeyCode::Delete | KeyCode::Backspace => {
                if let Some(cur) = self.active_state.selected()
                    && !self.active.is_empty()
                    && cur < self.active.len()
                {
                    let removed = self.active.remove(cur);
                    self.pool.push(removed);
                    self.sort_list.retain(|of| of.field != removed);
                    self.clamp_sort_selection();

                    if self.active.is_empty() {
                        self.active_state.select(None);
                    } else if cur >= self.active.len() {
                        self.active_state.select(Some(self.active.len() - 1));
                    }
                    self.pool_state.select(Some(self.pool.len() - 1));
                }
                FieldAction::Confirm
            }
            _ => FieldAction::Noop,
        }
    }

    fn on_sort_key(&mut self, key: crossterm::event::KeyEvent) -> FieldAction {
        use crossterm::event::KeyCode;
        use crossterm::event::KeyModifiers;

        match key.code {
            KeyCode::Up => {
                if let Some(cur) = self.sort_state.selected()
                    && cur > 0
                {
                    if key.modifiers.contains(KeyModifiers::SHIFT) {
                        self.sort_list.swap(cur, cur - 1);
                        self.sort_state.select(Some(cur - 1));
                        return FieldAction::Confirm;
                    }
                    self.sort_state.select(Some(cur - 1));
                }
                FieldAction::Noop
            }
            KeyCode::Down => {
                if let Some(cur) = self.sort_state.selected()
                    && cur < self.sort_list.len().saturating_sub(1)
                {
                    if key.modifiers.contains(KeyModifiers::SHIFT) {
                        self.sort_list.swap(cur, cur + 1);
                        self.sort_state.select(Some(cur + 1));
                        return FieldAction::Confirm;
                    }
                    self.sort_state.select(Some(cur + 1));
                }
                FieldAction::Noop
            }
            KeyCode::Char(' ') | KeyCode::Enter => {
                if let Some(cur) = self.sort_state.selected()
                    && cur < self.sort_list.len()
                {
                    self.sort_list[cur].direction = self.sort_list[cur].direction.flip();
                }
                FieldAction::Confirm
            }
            KeyCode::Delete | KeyCode::Backspace => {
                if let Some(cur) = self.sort_state.selected()
                    && !self.sort_list.is_empty()
                    && cur < self.sort_list.len()
                {
                    self.sort_list.remove(cur);
                    self.clamp_sort_selection();
                }
                FieldAction::Confirm
            }
            _ => FieldAction::Noop,
        }
    }

    fn clamp_sort_selection(&mut self) {
        if let Some(cur) = self.sort_state.selected()
            && cur >= self.sort_list.len()
        {
            self.sort_state.select(self.sort_list.len().checked_sub(1));
        }
    }

    fn rotate_focus(&mut self) {
        self.focus = match self.focus {
            FieldFocus::Pool => FieldFocus::Active,
            FieldFocus::Active => FieldFocus::SortList,
            FieldFocus::SortList => FieldFocus::Pool,
        };
        self.ensure_selection();
    }

    fn reset_to_defaults(&mut self) {
        self.active = JobField::defaults();
        self.sort_list = vec![OrderedField {
            field: JobField::Id,
            direction: SortDirection::Asc,
        }];

        let mut pool = JobField::enumerate();
        pool.retain(|f| !self.active.contains(f));
        self.pool = pool;

        self.pool_state
            .select(if self.pool.is_empty() { None } else { Some(0) });
        self.active_state.select(Some(0));
        self.sort_state.select(Some(0));
    }

    fn ensure_selection(&mut self) {
        if self.focus == FieldFocus::Pool
            && !self.pool.is_empty()
            && self.pool_state.selected().is_none()
        {
            self.pool_state.select(Some(0));
        } else if self.focus == FieldFocus::Active
            && !self.active.is_empty()
            && self.active_state.selected().is_none()
        {
            self.active_state.select(Some(0));
        } else if self.focus == FieldFocus::SortList
            && !self.sort_list.is_empty()
            && self.sort_state.selected().is_none()
        {
            self.sort_state.select(Some(0));
        }
    }
}

pub enum FieldAction {
    Noop,
    Dismiss,
    Confirm,
    Save,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent};

    #[test]
    fn removing_a_sorted_column_clamps_the_sort_cursor_before_repaint() {
        let id = OrderedField {
            field: JobField::Id,
            direction: SortDirection::Asc,
        };
        let mut picker = FieldSelector::new(JobField::defaults(), vec![id]);
        for key in [KeyCode::Down, KeyCode::Enter, KeyCode::Delete] {
            picker.handle_key(key.into());
        }
        assert_eq!(picker.sort_state.selected(), Some(0));

        picker.handle_key(KeyCode::Right.into());
        assert!(matches!(
            picker.handle_key(KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT)),
            FieldAction::Noop
        ));
        assert_eq!(picker.sort_list, vec![id]);
    }

    #[test]
    fn removing_the_only_sorted_column_clears_the_sort_cursor() {
        let mut picker = FieldSelector::new(JobField::defaults(), vec![]);
        picker.handle_key(KeyCode::Enter.into());
        picker.handle_key(KeyCode::Backspace.into());
        assert!(picker.sort_list.is_empty());
        assert_eq!(picker.sort_state.selected(), None);

        picker.handle_key(KeyCode::Right.into());
        assert!(matches!(
            picker.handle_key(KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT)),
            FieldAction::Noop
        ));
    }

    #[test]
    fn limit_and_left_are_optional_sortable_columns() {
        let picker = FieldSelector::new(JobField::defaults(), vec![]);
        for (field, code) in [(JobField::TimeLimit, "%l"), (JobField::TimeLeft, "%L")] {
            assert!(picker.pool.contains(&field));
            assert_eq!(field.format_code(), code);
            assert!(field.is_sortable());
        }
    }

    #[test]
    fn array_fields_are_optional_and_display_only() {
        let picker = FieldSelector::new(JobField::defaults(), vec![]);
        for (field, code) in [(JobField::ArrayJobId, "%F"), (JobField::ArrayTaskId, "%K")] {
            assert!(picker.pool.contains(&field));
            assert_eq!(field.format_code(), code);
            assert!(!field.is_sortable());
        }
    }

    #[test]
    fn enter_keeps_display_only_columns_out_of_the_sort_order() {
        use JobField::{Account, Id, PendReason, Priority, QoS, WorkDir};

        let columns = [Id, QoS, Account, WorkDir, PendReason, Priority];
        let mut picker = FieldSelector::new(columns.to_vec(), vec![]);
        for _ in columns {
            picker.handle_key(KeyCode::Enter.into());
            picker.handle_key(KeyCode::Down.into());
        }

        assert_eq!(picker.active, columns);
        assert_eq!(
            picker
                .sort_list
                .iter()
                .map(|key| key.field)
                .collect::<Vec<_>>(),
            [Id, Priority]
        );
    }

    #[test]
    fn gpu_can_be_added_to_the_table_but_not_to_the_sort_order() {
        let mut picker = FieldSelector::new(JobField::defaults(), vec![]);
        assert!(!picker.active.contains(&JobField::Gres));
        picker.handle_key(KeyCode::Left.into());
        let gpu = picker
            .pool
            .iter()
            .position(|f| *f == JobField::Gres)
            .unwrap();
        picker.pool_state.select(Some(gpu));
        picker.handle_key(KeyCode::Enter.into());
        assert_eq!(picker.active.last().unwrap().format_code(), "%b");

        picker.handle_key(KeyCode::Right.into());
        assert!(matches!(
            picker.handle_key(KeyCode::Enter.into()),
            FieldAction::Noop
        ));
        assert!(picker.sort_list.is_empty());
    }
}
