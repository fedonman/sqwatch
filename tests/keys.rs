use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
use sqwatch::{
    backend::{JobState, query::QueryParams},
    views::{
        fields::{FieldAction, FieldFocus, FieldSelector, JobField, OrderedField, SortDirection},
        filter_tree::{FilterTree, FilterTreeAction},
        widget_selector::{VisibleWidgets, WidgetSelector, WidgetSelectorAction},
    },
};

fn ctrl(ch: char) -> KeyEvent {
    KeyEvent::new(Char(ch), KeyModifiers::CONTROL)
}

#[test]
fn filter_checkboxes_apply_immediately_and_ctrl_r_clears_all_sections() {
    use FilterTreeAction::{Applied, Noop};

    let mut params = QueryParams {
        user: Some("alice".into()),
        name_pattern: Some("^train".into()),
        account: Some("project".into()),
        job_id_pattern: Some("^12345_".into()),
        ..QueryParams::default()
    };
    let mut tree = FilterTree::new();
    tree.sync_from_params(&params);
    let mut press = |key, params: &mut QueryParams| {
        tree.handle_key(
            key,
            params,
            &[JobState::Running],
            &["gpu".into()],
            &["normal".into()],
            &["node01".into()],
        )
    };

    for _ in 0..3 {
        assert_eq!(press(Down.into(), &mut params), Noop);
    }
    for toggle in [Enter, Char(' '), Enter, Char(' ')] {
        assert_eq!(press(Down.into(), &mut params), Noop);
        assert_eq!(press(toggle.into(), &mut params), Applied);
    }
    assert_eq!(params.statuses, [JobState::Running]);
    assert_eq!(params.nodes, ["node01"]);
    assert_eq!(params.partitions, ["gpu"]);
    assert_eq!(params.qos, ["normal"]);

    assert_eq!(press(Up.into(), &mut params), Noop);
    assert_eq!(press(Char(' ').into(), &mut params), Applied);
    assert!(params.partitions.is_empty());
    assert_eq!(press(Enter.into(), &mut params), Applied);
    assert_eq!(press(Char('r').into(), &mut params), Noop);
    assert_eq!(params.partitions, ["gpu"]);
    assert_eq!(press(ctrl('r'), &mut params), Applied);
    assert!(params.statuses.is_empty());
    assert!(params.nodes.is_empty());
    assert!(params.partitions.is_empty());
    assert!(params.qos.is_empty());
    assert!(params.user.is_none());
    assert!(params.name_pattern.is_none());
    assert!(params.account.is_none());
    assert!(params.job_id_pattern.is_none());
}

#[test]
fn moving_and_removing_a_column_keeps_its_sort_key_in_sync() {
    use FieldAction::{Confirm, Noop};
    use JobField::{Id, Name};

    let mut picker = FieldSelector::new(vec![Name], vec![]);
    assert!(matches!(picker.handle_key(Left.into()), Noop));
    assert_eq!(picker.focus, FieldFocus::Pool);
    assert!(matches!(picker.handle_key(Enter.into()), Confirm));
    assert_eq!(picker.active, [Name, Id]);
    assert!(!picker.pool.contains(&Id));

    picker.handle_key(Right.into());
    let move_up = KeyEvent::new(Up, KeyModifiers::SHIFT);
    assert!(matches!(picker.handle_key(move_up), Confirm));
    assert_eq!(picker.active, [Id, Name]);
    assert_eq!(picker.active_state.selected(), Some(0));
    for key in [Enter, Enter, Down, Enter, Tab] {
        picker.handle_key(key.into());
    }
    assert_eq!(picker.focus, FieldFocus::SortList);
    assert_eq!(picker.sort_list.len(), 2);
    assert!(matches!(picker.handle_key(move_up), Confirm));
    assert!(matches!(picker.handle_key(Enter.into()), Confirm));
    let id = OrderedField {
        field: Id,
        direction: SortDirection::Asc,
    };
    let name = OrderedField {
        field: Name,
        direction: SortDirection::Desc,
    };
    assert_eq!(picker.sort_list, [name, id]);

    picker.handle_key(Left.into());
    assert!(matches!(picker.handle_key(Delete.into()), Confirm));
    assert_eq!(picker.active, [Id]);
    assert!(picker.pool.contains(&Name));
    assert_eq!(picker.sort_list, [id]);
    assert!(matches!(picker.handle_key(ctrl('r')), Confirm));
    assert_eq!(picker.active, JobField::defaults());
    assert!(matches!(picker.handle_key(ctrl('s')), FieldAction::Save));
    assert!(matches!(
        picker.handle_key(Esc.into()),
        FieldAction::Dismiss
    ));
}

#[test]
fn widget_selector_only_deletes_custom_widgets() {
    use WidgetSelectorAction::{Changed, Dismiss, Noop, Save};

    let mut picker = WidgetSelector::new();
    let mut widgets = VisibleWidgets::default();
    assert_eq!(picker.handle_key(Enter.into(), &mut widgets), Changed);
    assert!(widgets.filters);
    assert_eq!(picker.handle_key(Delete.into(), &mut widgets), Noop);

    for delete in [ctrl('d'), Delete.into()] {
        assert_eq!(picker.handle_key(ctrl('a'), &mut widgets), Noop);
        for key in [Char('x'), Backspace, Char('A'), Enter, Char('a')] {
            assert_eq!(picker.handle_key(key.into(), &mut widgets), Noop);
        }
        assert!(widgets.custom.is_empty());
        assert_eq!(picker.handle_key(Enter.into(), &mut widgets), Changed);
        assert_eq!(widgets.custom[0].title, "A");
        assert_eq!(widgets.custom[0].filename, "a");
        assert!(widgets.custom[0].visible);
        assert_eq!(picker.handle_key(Char(' ').into(), &mut widgets), Changed);
        assert!(!widgets.custom[0].visible);
        assert_eq!(picker.handle_key(delete, &mut widgets), Changed);
        assert!(widgets.custom.is_empty());
    }
    assert_eq!(picker.handle_key(ctrl('a'), &mut widgets), Noop);
    assert_eq!(picker.handle_key(Esc.into(), &mut widgets), Noop);
    assert_eq!(picker.handle_key(ctrl('s'), &mut widgets), Save);
    assert_eq!(picker.handle_key(Esc.into(), &mut widgets), Dismiss);
}
