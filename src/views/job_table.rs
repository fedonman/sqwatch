use std::collections::HashSet;

use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table, TableState},
};

use crate::backend::{Job, JobState};
use crate::views::fields::{JobField, OrderedField, SortDirection};
use crate::views::theme::{DIM_BORDER, ROW_HIGHLIGHT_BG};

pub struct JobTable {
    pub tbl_state: TableState,
    pub jobs: Vec<Job>,
    pub marked: Vec<usize>,
    pub primary_sort_col: usize,
    pub sort_asc: bool,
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
            marked: Vec::new(),
            primary_sort_col: 0,
            sort_asc: true,
        }
    }

    pub fn set_jobs(&mut self, data: Vec<Job>) {
        // Preserve marked selections across refreshes by remapping via job ID
        let marked_ids: HashSet<&str> = self
            .marked
            .iter()
            .filter_map(|&i| self.jobs.get(i))
            .map(|j| j.job_id.as_str())
            .collect();

        // Preserve cursor position by job ID
        let focused_id = self
            .tbl_state
            .selected()
            .and_then(|i| self.jobs.get(i))
            .map(|j| j.job_id.clone());

        // Keep cancellation order aligned with the refreshed table.
        self.marked = data
            .iter()
            .enumerate()
            .filter(|(_, j)| marked_ids.contains(j.job_id.as_str()))
            .map(|(i, _)| i)
            .collect();
        self.jobs = data;

        // Restore cursor position
        if let Some(ref id) = focused_id
            && let Some(pos) = self.jobs.iter().position(|j| &j.job_id == id)
        {
            self.tbl_state.select(Some(pos));
            return;
        }

        if let Some(sel) = self.tbl_state.selected() {
            if sel >= self.jobs.len() {
                self.tbl_state.select(Some(0));
            }
        } else if !self.jobs.is_empty() {
            self.tbl_state.select(Some(0));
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
        !self.jobs.is_empty() && self.marked.len() == self.jobs.len()
    }

    pub fn mark_all(&mut self) {
        self.marked = (0..self.jobs.len()).collect();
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
        if self.jobs.is_empty() {
            return false;
        }
        let prev = self.tbl_state.selected();
        let next = match prev {
            Some(i) if i >= self.jobs.len() - 1 => 0,
            Some(i) => i + 1,
            None => 0,
        };
        self.tbl_state.select(Some(next));
        prev != Some(next)
    }

    pub fn retreat(&mut self) -> bool {
        if self.jobs.is_empty() {
            return false;
        }
        let prev = self.tbl_state.selected();
        let next = match prev {
            Some(0) => self.jobs.len() - 1,
            Some(i) => i - 1,
            None => 0,
        };
        self.tbl_state.select(Some(next));
        prev != Some(next)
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
                .style(Style::default().fg(Color::Rgb(255, 170, 50)))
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
                .fg(Color::Rgb(200, 120, 255))
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::UNDERLINED);

            Cell::from(format!("{}{}", f.heading(), indicator)).style(sty)
        });

        let header = Row::new(header_cells)
            .style(Style::default().bg(Color::Rgb(25, 15, 40)))
            .height(1);

        let marked: HashSet<_> = self.marked.iter().copied().collect();
        let data_rows = self.jobs.iter().enumerate().map(|(i, job)| {
            let is_marked = marked.contains(&i);
            let tint = state_color(job.state);

            let row_style = if is_marked {
                Style::default()
                    .fg(Color::Rgb(15, 12, 25))
                    .bg(tint)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(tint)
            };

            let cells: Vec<Cell> = visible
                .iter()
                .map(|f| {
                    let txt = match f {
                        JobField::Id => job.job_id.clone(),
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

        let widths: Vec<Constraint> = visible
            .iter()
            .map(|f| match f {
                JobField::Name => Constraint::Min(15),
                JobField::WorkDir => Constraint::Min(20),
                JobField::SubmitTime | JobField::StartTime | JobField::EndTime => {
                    Constraint::Length(19)
                }
                other => other.width_hint(),
            })
            .collect();

        let caption = format!("{} Jobs", self.jobs.len());
        let table = Table::new(data_rows, widths)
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
                        Color::Magenta
                    } else {
                        DIM_BORDER
                    })),
            )
            .row_highlight_style(
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .bg(ROW_HIGHLIGHT_BG),
            )
            .highlight_symbol(" \u{25b8} ");

        frame.render_stateful_widget(table, area, &mut self.tbl_state);
    }

    pub fn focused_job(&self) -> Option<&Job> {
        self.tbl_state.selected().and_then(|i| self.jobs.get(i))
    }

    pub fn marked_job_ids(&self) -> Vec<String> {
        self.marked
            .iter()
            .filter_map(|&i| self.jobs.get(i))
            .map(|j| j.job_id.clone())
            .collect()
    }
}

fn state_color(s: JobState) -> Color {
    match s {
        JobState::Pending => Color::Rgb(255, 170, 50),
        JobState::Running | JobState::Completing => Color::Rgb(50, 210, 170),
        JobState::Completed => Color::Rgb(120, 140, 180),
        JobState::Failed
        | JobState::Timeout
        | JobState::NodeFail
        | JobState::BootFail
        | JobState::OutOfMemory => Color::Rgb(230, 70, 70),
        JobState::Cancelled | JobState::Preempted => Color::Rgb(200, 180, 50),
        JobState::Suspended => Color::Rgb(180, 130, 255),
        JobState::Unknown => Color::Rgb(180, 180, 180),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let job = |id: &str| Job {
            job_id: id.into(),
            ..Job::default()
        };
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
}
