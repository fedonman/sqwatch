use std::collections::HashMap;

use crossterm::event::KeyCode;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};

use crate::views::theme::THEME;

const FIRST: &[&str] = &[
    "JobId",
    "JobName",
    "JobState",
    "Reason",
    "Dependency",
    "ExitCode",
    "RunTime",
    "TimeLimit",
    "StartTime",
    "EndTime",
    "NodeList",
    "BatchHost",
    "TRES",
    "ReqTRES",
    "AllocTRES",
    "Restarts",
    "Requeue",
];

fn ordered_keys(fields: &HashMap<String, String>) -> Vec<&str> {
    let mut keys: Vec<_> = fields.keys().map(String::as_str).collect();
    keys.sort_unstable_by_key(|&key| {
        let rank = FIRST.iter().position(|&k| k == key).unwrap_or(FIRST.len());
        (rank, key)
    });
    keys
}

fn cell(text: &str) -> Paragraph<'_> {
    Paragraph::new(text).wrap(Wrap { trim: false })
}

struct Field {
    key: String,
    value: String,
    height: usize,
}

#[derive(Default)]
pub(crate) struct JobDetailPopup {
    pub job_id: String,
    pub loading: bool,
    offset: usize,
    page: usize,
    width: u16,
    key_width: u16,
    rows: Vec<Field>,
}

impl JobDetailPopup {
    pub fn new(job_id: String) -> Self {
        Self {
            job_id,
            loading: true,
            ..Self::default()
        }
    }

    pub fn finish(&mut self, fields: Option<&HashMap<String, String>>) {
        self.loading = false;
        if let Some(fields) = fields {
            self.rows = ordered_keys(fields)
                .into_iter()
                .map(|key| Field {
                    key: key.to_owned(),
                    value: fields[key].clone(),
                    height: 0,
                })
                .collect();
        }
    }

    pub fn handle_key(&mut self, code: KeyCode) {
        self.offset = match code {
            KeyCode::Up => self.offset.saturating_sub(1),
            KeyCode::Down => self.offset.saturating_add(1),
            KeyCode::PageUp => self.offset.saturating_sub(self.page),
            KeyCode::PageDown => self.offset.saturating_add(self.page),
            KeyCode::Home => 0,
            KeyCode::End => usize::MAX,
            _ => self.offset,
        };
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        frame.render_widget(Clear, area);
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(THEME.accent))
            .style(Style::default().bg(THEME.popup_bg).fg(THEME.text))
            .title(format!(" Job {} (as of last refresh) ", self.job_id))
            .title_bottom(" Esc close · ↑↓ scroll · PgUp/PgDn · Home/End ");
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.is_empty() || inner.width < 5 {
            return;
        }

        if self.rows.is_empty() {
            let message = if self.loading {
                "Loading job details…"
            } else {
                "Job details unavailable from scontrol."
            };
            frame.render_widget(cell(message), inner);
            return;
        }

        if self.width != inner.width {
            self.width = inner.width;
            // scontrol field names are ASCII. Leave room for values even
            // when a field name is wider than half the popup.
            let longest = self.rows.iter().map(|r| r.key.len()).max().unwrap_or(0);
            self.key_width = longest.min(usize::from(inner.width / 2)) as u16;
            let value_width = inner.width - self.key_width - 1;
            for row in &mut self.rows {
                row.height = cell(&row.key)
                    .line_count(self.key_width)
                    .max(cell(&row.value).line_count(value_width));
            }
        }

        self.page = usize::from(inner.height);
        let total: usize = self.rows.iter().map(|r| r.height).sum();
        self.offset = self.offset.min(total.saturating_sub(self.page));
        let mut skip = self.offset;
        let mut y = inner.y;
        for row in &self.rows {
            if skip >= row.height {
                skip -= row.height;
                continue;
            }
            let visible = (row.height - skip).min(usize::from(inner.bottom() - y)) as u16;
            let scroll = (u16::try_from(skip).unwrap_or(u16::MAX), 0);
            let x = inner.x + self.key_width + 1;
            frame.render_widget(
                cell(&row.key)
                    .style(Style::default().fg(THEME.key))
                    .scroll(scroll),
                Rect::new(inner.x, y, self.key_width, visible),
            );
            frame.render_widget(
                cell(&row.value).scroll(scroll),
                Rect::new(x, y, inner.right() - x, visible),
            );
            y += visible;
            if y == inner.bottom() {
                break;
            }
            skip = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::commands::parse_scontrol_kv;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn pending_job_shows_common_fields_first_and_every_other_key_in_order() {
        let fields = parse_scontrol_kv(include_str!("../../tests/fixtures/scontrol_pending.txt"));
        let keys = ordered_keys(&fields);
        assert_eq!(
            &keys[..14],
            [
                "JobId",
                "JobName",
                "JobState",
                "Reason",
                "Dependency",
                "ExitCode",
                "RunTime",
                "TimeLimit",
                "StartTime",
                "EndTime",
                "NodeList",
                "ReqTRES",
                "Restarts",
                "Requeue",
            ]
        );
        assert_eq!(keys.len(), 32);
        assert!(keys[14..].is_sorted());
        assert_eq!(fields["Dependency"], "afterok:1001");
        assert_eq!(fields["Command"], "/home/bob/Smith Lab/preprocess.sh");
        assert_eq!(fields["NumTasks"], "1");
        assert_eq!(fields["CPUs/Task"], "4");
        assert_eq!(fields["ReqTRES"], "cpu=4,mem=8G,node=1,billing=4");
    }

    fn draw(popup: &mut JobDetailPopup, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| popup.render(f, f.area())).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect()
    }

    #[test]
    fn wrapped_values_scroll_by_line_and_page_and_refit_after_resize() {
        let fields = parse_scontrol_kv("JobId=7 WorkDir=/very/long/path/to/a/large/work/directory");
        let mut popup = JobDetailPopup::new("7".into());
        popup.finish(Some(&fields));
        let top = draw(&mut popup, 22, 4);
        assert!(top.contains("JobId   7"), "{top}");
        assert!(top.contains("WorkDir /very/long/"));
        popup.handle_key(KeyCode::Down);
        assert!(!draw(&mut popup, 22, 4).contains("JobId"));
        popup.handle_key(KeyCode::PageDown);
        let bottom = draw(&mut popup, 22, 4);
        assert!(bottom.contains("tory"), "{bottom}");
        popup.handle_key(KeyCode::End);
        assert_eq!(draw(&mut popup, 22, 4), bottom);
        popup.handle_key(KeyCode::PageUp);
        popup.handle_key(KeyCode::Up);
        assert_eq!(draw(&mut popup, 22, 4), top);
        popup.handle_key(KeyCode::End);
        assert!(draw(&mut popup, 80, 5).contains(&fields["WorkDir"]));
        draw(&mut popup, 2, 1);
    }
}
