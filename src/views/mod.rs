pub mod chrome;
pub mod custom_widget;
pub mod fields;
pub mod filter_tree;
pub(crate) mod job_detail;
pub mod job_table;
pub mod output_widget;
pub mod script_widget;
pub mod theme;
pub mod widget_selector;
pub mod wrap_index;

/// Exercise both kinds of output pane starting at the bottom, 12 rows down.
#[cfg(test)]
fn check_follow_keys(mut press: impl FnMut(crossterm::event::KeyEvent) -> (usize, bool)) {
    use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};

    let ctrl = |ch| KeyEvent::new(Char(ch), KeyModifiers::CONTROL);
    for (key, position, following) in [
        (Char('f').into(), 12, false),
        (Char('f').into(), 12, true),
        (Up.into(), 11, false),
        (Down.into(), 12, true),
        (PageUp.into(), 2, false),
        (ctrl('u'), 0, false),
        (ctrl('d'), 10, false),
        (PageDown.into(), 12, true),
        (Home.into(), 0, false),
    ] {
        assert_eq!(press(key), (position, following), "{key:?}");
    }
    // End re-enables following. The next draw moves to the current tail.
    assert!(press(End.into()).1);
}
