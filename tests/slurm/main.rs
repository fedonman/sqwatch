#![cfg(unix)]

mod support;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Terminal,
    backend::TestBackend,
    style::{Color, Modifier},
};
use sqwatch::{
    backend::{
        Job, JobState,
        commands::{
            cancel_jobs, check_slurm_available, list_nodes, list_qos, run_cmd, scontrol_show_job,
        },
        query::{QueryParams, fetch_jobs},
    },
    core::{
        config::{load_filters, save_columns, save_filters, save_layout},
        input::Signal,
    },
    dashboard::{Dashboard, FocusWidget},
    views::{fields::JobField, widget_selector::VisibleWidgets},
};
use std::{fs, path::PathBuf};
use support::{calls, with_slurm, with_slurm_env};
use tokio::runtime::Builder;

#[test]
fn dashboard_loads_jobs_and_sidebar_from_slurm() {
    with_slurm("ok", || {
        let dashboard = Dashboard::new().unwrap();
        assert_eq!(dashboard.known_partitions, ["gpu", "cpu"]);
        assert_eq!(dashboard.known_nodes, ["node01", "node02"]);
        assert_eq!(
            dashboard.known_qos,
            ["normal", "high", "research_gpu", "research_cpu"]
        );
        assert!(dashboard.params.user.is_none());
        assert_eq!(dashboard.table.jobs.len(), 3);
        assert_eq!(dashboard.table.jobs[0].job_id, "1001");
        assert_eq!(dashboard.table.jobs[1].state, JobState::Pending);
        let queue = calls("squeue");
        assert_eq!(queue.len(), 2);
        assert_eq!(queue[0], ["--version"]);
        assert_eq!(queue[1], dashboard.params.build_args());
        assert!(!queue[1].iter().any(|arg| arg == "--user"));
        assert_eq!(
            calls("sacctmgr"),
            [["-n", "-P", "show", "qos", "format=name"]]
        );
        assert_eq!(calls("sinfo").len(), 2);
    });
}

#[test]
fn long_qos_names_with_a_shared_prefix_reach_squeue_intact() {
    with_slurm("ok", || {
        let rt = Builder::new_current_thread().build().unwrap();
        let params = QueryParams {
            qos: rt.block_on(list_qos()).unwrap(),
            ..QueryParams::default()
        };
        rt.block_on(fetch_jobs(&params)).unwrap();
        let query = &calls("squeue")[0];
        assert!(
            query
                .windows(2)
                .any(|args| args == ["--qos", "normal,high,research_gpu,research_cpu"])
        );
    });
}

#[test]
fn fetch_jobs_intersects_checkbox_filters_and_user_before_formatting() {
    with_slurm("ok", || {
        let rt = Builder::new_current_thread().build().unwrap();
        let ids = |params: &QueryParams| {
            rt.block_on(fetch_jobs(params))
                .unwrap()
                .into_iter()
                .map(|job| job.job_id)
                .collect::<Vec<_>>()
        };
        let mut params = QueryParams {
            fmt: "%i".into(),
            statuses: vec![JobState::Pending],
            partitions: vec!["cpu".into()],
            qos: vec!["normal".into()],
            ..QueryParams::default()
        };
        assert_eq!(ids(&params), ["1002"]);

        params.statuses.clear(); // --states all includes completed jobs
        params.partitions = vec!["gpu".into()];
        params.qos = vec!["high".into()];
        assert_eq!(ids(&params), ["1003"]);

        params.statuses = vec![JobState::Pending, JobState::Completed];
        params.partitions.push("cpu".into());
        params.qos.push("normal".into());
        assert_eq!(ids(&params), ["1002", "1003"]);
        params.user = Some("bob".into());
        assert_eq!(ids(&params), ["1002"]);
        params.partitions = vec!["gpu".into(), "cpu-long".into()];
        assert!(ids(&params).is_empty());
    });
}

#[test]
fn toggling_pending_refreshes_the_dashboard_rows() {
    use KeyCode::*;

    with_slurm("ok", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.visible_widgets.filters = true;
        dashboard.focus = FocusWidget::Sidebar;
        dashboard.refresh_secs = 60;
        assert_eq!(dashboard.table.jobs.len(), 3);
        for key in [Down, Down, Down, Down, Char(' ')] {
            press(&mut dashboard, key.into());
        }
        assert_eq!(dashboard.params.statuses, [JobState::Pending]);
        let start = std::time::Instant::now();
        while dashboard.table.jobs.len() == 3 {
            assert!(start.elapsed().as_secs() < 5, "filter was not applied");
            send(&mut dashboard, Signal::Timer);
        }
        assert_eq!(dashboard.table.jobs.len(), 1);
        assert_eq!(dashboard.table.jobs[0].job_id, "1002");
        let screen = send(&mut dashboard, Signal::Timer);
        assert!(screen.contains("1002"), "{screen}");
        assert!(
            !screen.contains("1001") && !screen.contains("1003"),
            "{screen}"
        );
    });
}

#[test]
fn first_run_queries_the_login_until_the_user_clears_and_saves_it() {
    with_slurm_env("ok", &[("USER", "bob")], || {
        save_columns(&[JobField::Id], &[]).unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        let query = &calls("squeue")[1];
        assert!(query.windows(2).any(|args| args == ["--user", "bob"]));
        assert!(query.windows(2).any(|args| args == ["--states", "all"]));
        assert_eq!(dashboard.params.columns(), ["%i", "%T"]);
        assert_eq!(dashboard.table.jobs.len(), 1);
        assert_eq!(dashboard.table.jobs[0].job_id, "1002");

        let ctrl = |ch| KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
        press(&mut dashboard, ctrl('w'));
        press(&mut dashboard, KeyCode::Enter.into());
        press(&mut dashboard, KeyCode::Esc.into());
        let screen = press(&mut dashboard, KeyCode::BackTab.into());
        assert!(screen.contains("Username (exact)"));
        assert!(
            screen
                .chars()
                .skip(3 * 80)
                .collect::<String>()
                .contains("bob")
        );
        assert!(screen.contains("States (all)"));

        press(&mut dashboard, KeyCode::Enter.into());
        press(&mut dashboard, ctrl('u'));
        let cleared = press(&mut dashboard, ctrl('s'));
        assert!(cleared.contains("Username (all)"));
        assert!(load_filters().unwrap().unwrap().user.is_none());

        let restored = Dashboard::new().unwrap();
        assert!(restored.params.user.is_none());
        assert_eq!(restored.table.jobs.len(), 3);
        assert!(restored.notice.is_empty());
    });
}

fn start_with_saved_filters(json: &str) -> Dashboard {
    let dir = PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").unwrap()).join("sqwatch");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("filters.json");
    fs::write(&path, json).unwrap();
    let dashboard = Dashboard::new().unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), json);
    dashboard
}

#[test]
fn invalid_saved_user_regex_warns_about_all_users_and_keeps_name_filter() {
    with_slurm_env("ok", &[("USER", "bob")], || {
        let dashboard = start_with_saved_filters(r#"{"user":"[","name_pattern":"^train"}"#);
        assert!(dashboard.params.user.is_none());
        assert!(!calls("squeue")[1].iter().any(|arg| arg == "--user"));
        assert_eq!(dashboard.table.jobs.len(), 1);
        assert_eq!(dashboard.table.jobs[0].user, "alice");
        assert!(
            dashboard
                .notice
                .contains("Invalid saved user regex (all users)")
        );
    });
}

#[test]
fn invalid_saved_name_regex_warns_and_keeps_user_filter() {
    with_slurm("ok", || {
        let dashboard = start_with_saved_filters(r#"{"user":"^bob$","name_pattern":"("}"#);
        assert!(dashboard.params.name_pattern.is_none());
        assert_eq!(dashboard.table.jobs.len(), 1);
        assert_eq!(dashboard.table.jobs[0].user, "bob");
        assert!(
            dashboard
                .notice
                .contains("Invalid saved name regex (all names)")
        );
    });
}

#[test]
fn invalid_saved_job_id_regex_warns_and_keeps_the_name_filter() {
    with_slurm("ok", || {
        let dashboard =
            start_with_saved_filters(r#"{"job_id_pattern":"[","name_pattern":"^train"}"#);
        assert!(dashboard.params.job_id_pattern.is_none());
        assert!(dashboard.notice.contains("Invalid saved job ID regex"));
        assert_eq!(dashboard.table.jobs.len(), 1);
        assert_eq!(dashboard.table.jobs[0].job_id, "1001");
    });
}

#[test]
fn unknown_saved_states_warn_and_keep_known_states() {
    with_slurm("ok", || {
        let dashboard = start_with_saved_filters(r#"{"statuses":["RUNNIN","PD","BAD","RUNNING"]}"#);
        assert!(
            calls("squeue")[1]
                .windows(2)
                .any(|args| args == ["--states", "PENDING,RUNNING"])
        );
        assert!(dashboard.notice.contains("RUNNIN, BAD"));
        assert!(dashboard.notice.contains("PENDING, RUNNING"));
    });
}

#[test]
fn invalid_saved_filters_warn_together_on_startup() {
    with_slurm_env("ok", &[("USER", "bob")], || {
        let mut dashboard =
            start_with_saved_filters(r#"{"user":"[","name_pattern":"(","statuses":["RUNNIN"]}"#);
        assert_eq!(dashboard.table.jobs.len(), 3);
        assert!(dashboard.params.statuses.is_empty());
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| dashboard.draw(frame)).unwrap();
        let screen = terminal.backend().to_string();
        for expected in ["all users", "name regex", "RUNNIN", "all states"] {
            assert!(screen.contains(expected), "{screen}");
        }
    });
}

#[test]
fn empty_saved_user_keeps_all_users_without_a_warning() {
    with_slurm_env("ok", &[("USER", "bob")], || {
        let dashboard = start_with_saved_filters(r#"{"user":""}"#);
        assert!(dashboard.params.account.is_none());
        assert_eq!(dashboard.table.jobs.len(), 3);
        assert!(dashboard.notice.is_empty());
    });
}

#[test]
fn saved_account_and_user_reach_squeue_with_both_columns_hidden() {
    with_slurm("ok", || {
        save_layout(&VisibleWidgets {
            filters: true,
            ..VisibleWidgets::default()
        })
        .unwrap();
        save_columns(&[JobField::Id], &[]).unwrap();
        save_filters(&QueryParams {
            user: Some("alice".into()),
            account: Some("lab.2026".into()),
            ..QueryParams::default()
        })
        .unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        let query = &calls("squeue")[1];
        assert!(query.windows(2).any(|args| args == ["--user", "alice"]));
        assert!(
            query
                .windows(2)
                .any(|args| args == ["--account", "lab.2026"])
        );
        assert_eq!(dashboard.params.columns(), ["%i", "%T"]);

        dashboard.focus = FocusWidget::Sidebar;
        let ctrl = |ch| KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
        for key in [KeyCode::Down, KeyCode::Down, KeyCode::Enter] {
            press(&mut dashboard, key.into());
        }
        let screen = press(&mut dashboard, KeyCode::Char(',').into());
        assert!(screen.contains("Account"));
        assert!(screen.contains("lab.2026,"));
        press(&mut dashboard, ctrl('s'));
        assert!(dashboard.filter_tree.is_editing());
        assert!(dashboard.notice.contains("single account"));
        assert_eq!(dashboard.params.account.as_deref(), Some("lab.2026"));

        press(&mut dashboard, ctrl('u'));
        press(&mut dashboard, ctrl('s'));
        assert!(!dashboard.filter_tree.is_editing());
        let saved = load_filters().unwrap().unwrap();
        assert!(saved.account.is_none());
        assert_eq!(saved.user.as_deref(), Some("alice"));
        let args = dashboard.params.build_args();
        assert!(!args.iter().any(|arg| arg == "--account"));
    });
}

#[test]
fn invalid_saved_account_warns_and_preserves_the_user() {
    with_slurm("ok", || {
        let dashboard = start_with_saved_filters(r#"{"user":"alice","account":"lab1,lab2"}"#);
        assert!(dashboard.notice.contains("Invalid saved account"));
        let query = &calls("squeue")[1];
        assert!(!query.iter().any(|arg| arg == "--account"));
        assert!(query.windows(2).any(|args| args == ["--user", "alice"]));
    });
}

#[test]
fn job_id_filter_matches_array_rows_before_grouping_with_id_hidden() {
    use KeyCode::*;

    with_slurm("arrays", || {
        save_columns(&[JobField::Name], &[]).unwrap();
        save_layout(&VisibleWidgets {
            filters: true,
            ..VisibleWidgets::default()
        })
        .unwrap();
        save_filters(&QueryParams {
            job_id_pattern: Some("^12345_".into()),
            ..QueryParams::default()
        })
        .unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        assert_eq!(dashboard.params.columns(), ["%j", "%i", "%T"]);
        assert!(
            !calls("squeue")[1]
                .iter()
                .any(|arg| arg.starts_with("--jobs"))
        );
        let ids: Vec<_> = dashboard
            .table
            .jobs
            .iter()
            .map(|j| j.job_id.as_str())
            .collect();
        assert_eq!(ids, ["12345_7", "12345_[8-5000%10]", "12345_6"]);

        let screen = press(&mut dashboard, BackTab.into());
        for label in [
            "Username",
            "Job Name",
            "Account",
            "Job ID",
            "^12345_",
            "States (all)",
        ] {
            assert!(screen.contains(label), "{screen}");
        }
        for key in [Down, Down, Down, Enter, Char('7'), Char('$'), Char('[')] {
            press(&mut dashboard, key.into());
        }
        let save = KeyEvent::new(Char('s'), KeyModifiers::CONTROL);
        press(&mut dashboard, save);
        assert!(dashboard.filter_tree.is_editing());
        assert_eq!(dashboard.params.job_id_pattern.as_deref(), Some("^12345_"));
        assert_eq!(
            load_filters().unwrap().unwrap().job_id_pattern.as_deref(),
            Some("^12345_")
        );

        press(&mut dashboard, Backspace.into());
        press(&mut dashboard, save);
        let mut restored = Dashboard::new().unwrap();
        assert_eq!(restored.params.job_id_pattern.as_deref(), Some("^12345_7$"));
        assert_eq!(restored.table.jobs.len(), 1);
        assert_eq!(restored.table.jobs[0].job_id, "12345_7");
        let grouped = press(&mut restored, Char('g').into());
        assert!(grouped.contains("12345  1 task"), "{grouped}");
    });
}

#[test]
fn clearing_a_task_id_that_only_occurs_in_a_range_restores_the_queue() {
    use KeyCode::*;

    with_slurm("arrays", || {
        let mut dashboard = start_with_saved_filters(r#"{"job_id_pattern":"^12345_8$"}"#);
        assert!(dashboard.table.jobs.is_empty());
        dashboard.visible_widgets.filters = true;
        dashboard.focus = FocusWidget::Sidebar;
        dashboard.filter_tree.sync_from_params(&dashboard.params);
        for key in [Down, Down, Down, Enter] {
            press(&mut dashboard, key.into());
        }
        let ctrl = |ch| KeyEvent::new(Char(ch), KeyModifiers::CONTROL);
        press(&mut dashboard, ctrl('u'));
        press(&mut dashboard, ctrl('s'));
        assert!(dashboard.params.job_id_pattern.is_none());
        assert!(load_filters().unwrap().unwrap().job_id_pattern.is_none());
        let start = std::time::Instant::now();
        while dashboard.table.jobs.is_empty() {
            assert!(start.elapsed().as_secs() < 5, "filter was not cleared");
            send(&mut dashboard, Signal::Timer);
        }
        assert_eq!(dashboard.table.jobs.len(), 4);
    });
}

#[test]
fn saved_user_and_name_patterns_work_with_both_columns_hidden() {
    with_slurm_env("ok", &[("USER", "bob")], || {
        save_filters(&QueryParams {
            user: Some(r"^\w{5}$".into()),
            name_pattern: Some("^[ep]".into()),
            ..QueryParams::default()
        })
        .unwrap();
        save_columns(&[JobField::Id], &[]).unwrap();
        let dashboard = Dashboard::new().unwrap();
        assert!(!calls("squeue")[1].iter().any(|arg| arg == "--user"));
        assert_eq!(dashboard.params.columns(), ["%i", "%u", "%j", "%T"]);
        assert_eq!(dashboard.table.jobs.len(), 1);
        assert_eq!(dashboard.table.jobs[0].job_id, "1003");
    });
}

#[test]
fn startup_filter_keeps_probe_warnings_visible() {
    with_slurm("fail-sinfo", || {
        let screen = first_frame_with_saved_user_regex();
        assert!(screen.contains("no partitions (sinfo: controller unavailable)"));
        assert!(screen.contains("no nodes (sinfo: controller unavailable)"));
    });
}

#[test]
fn startup_filter_shows_percentage_without_warnings() {
    with_slurm("ok", || {
        let screen = first_frame_with_saved_user_regex();
        assert!(screen.contains("Filtered: 1/3 total (33.3%)"));
    });
}

fn first_frame_with_saved_user_regex() -> String {
    save_filters(&QueryParams {
        user: Some("^bob$".into()),
        ..QueryParams::default()
    })
    .unwrap();
    let mut dashboard = Dashboard::new().unwrap();
    assert_eq!(dashboard.table.jobs.len(), 1);
    assert_eq!(dashboard.table.jobs[0].user, "bob");
    let mut terminal = Terminal::new(TestBackend::new(160, 24)).unwrap();
    terminal.draw(|frame| dashboard.draw(frame)).unwrap();
    terminal.backend().to_string()
}

#[test]
fn a_dot_in_the_login_does_not_match_another_account() {
    with_slurm_env("ok", &[("USER", "a.ice")], || {
        let dashboard = Dashboard::new().unwrap();
        assert_eq!(dashboard.params.user.as_deref(), Some(r"^a\.ice$"));
        assert!(dashboard.table.jobs.is_empty());
    });
}

#[test]
fn default_table_fits_a_normal_terminal_and_a_wide_one() {
    with_slurm("ok", || {
        for (width, new_width) in [(80, 200), (200, 80)] {
            let mut dashboard = Dashboard::new().unwrap();
            dashboard.table.set_jobs(vec![Job {
                job_id: "1234567890".into(),
                name: "train".into(),
                state: JobState::OutOfMemory,
                time: "123-12:34:56".into(),
                user: "alice".into(),
                ..Job::default()
            }]);
            let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
            terminal.draw(|frame| dashboard.draw(frame)).unwrap();
            let buffer = terminal.backend().buffer();
            let row = |y: u16| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            assert!(row(4).contains("ID ▲ Name State Time User"), "{}", row(4));
            assert!(
                row(5).contains("1234567890 train OUT_OF_MEMORY 123-12:34:56 alice"),
                "{}",
                row(5)
            );
            assert!(dashboard.visible_widgets.script);
            assert_eq!(dashboard.visible_widgets.stdout, width == 200);

            let mut resized = Terminal::new(TestBackend::new(new_width, 24)).unwrap();
            resized.draw(|frame| dashboard.draw(frame)).unwrap();
            assert_eq!(dashboard.visible_widgets.stdout, width == 200);
            assert_eq!(dashboard.visible_fields, JobField::defaults());
        }
    });
}

#[test]
fn bat_uses_the_first_script_pane_width_and_inherits_the_theme() {
    check_script_colors("", true);
}

#[test]
fn a_nonempty_no_color_disables_dashboard_and_script_colors() {
    check_script_colors("0", false);
}

#[test]
fn focus_and_invalid_filters_stay_visible_without_color() {
    with_slurm_env("ok", &[("NO_COLOR", "1")], || {
        let mut dashboard = Dashboard::new().unwrap();
        let columns = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(press(&mut dashboard, columns).contains("╔Selected Columns"));
        press(&mut dashboard, KeyCode::Esc.into());
        dashboard.visible_widgets.filters = true;
        dashboard.focus = FocusWidget::Sidebar;
        press(&mut dashboard, KeyCode::Enter.into());
        let invalid = press(&mut dashboard, KeyCode::Char('[').into());
        assert!(invalid.contains("╔ Username (invalid) "));
    });
}

fn check_script_colors(no_color: &str, colors: bool) {
    with_slurm_env(
        "ok",
        &[("NO_COLOR", no_color), ("BAT_THEME", "Dracula")],
        || {
            let mut dashboard = Dashboard::new().unwrap();
            dashboard.table.flip_selection();
            // The isolated PATH has no 'which'. Supply a cached detail before drawing.
            dashboard.script.has_bat = true;
            dashboard.script.ensure_job("1001", "train_model");
            dashboard
                .script
                .set_detail(&scontrol_show_job("1001").unwrap());
            let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
            let start = std::time::Instant::now();
            while dashboard.script.body.is_empty() {
                assert!(start.elapsed().as_secs() < 5, "script did not load");
                terminal.draw(|frame| dashboard.draw(frame)).unwrap();
                dashboard.script.poll_updates();
            }
            terminal.draw(|frame| dashboard.draw(frame)).unwrap();
            let invocations = calls("bat");
            assert_eq!(invocations.len(), 1);
            let args = &invocations[0];
            assert!(args.contains(&"--terminal-width=18".into()));
            assert!(!args.iter().any(|arg| arg.starts_with("--theme")));
            let color = if colors {
                "--color=always"
            } else {
                "--color=never"
            };
            assert!(args.contains(&color.into()));
            let buffer = terminal.backend().buffer();
            assert_eq!(buffer[(61, 4)].symbol(), "D");
            if colors {
                assert_eq!(buffer[(61, 4)].fg, Color::Rgb(98, 114, 164));
                assert_ne!(buffer[(0, 0)].bg, Color::Reset);
            } else {
                assert_eq!(buffer[(2, 1)].symbol(), "s");
                assert!(buffer[(4, 5)].modifier.contains(Modifier::REVERSED));
                assert!(
                    buffer
                        .content
                        .iter()
                        .all(|cell| cell.fg == Color::Reset && cell.bg == Color::Reset)
                );
            }
        },
    );
}

#[test]
fn job_details_and_cancellation_use_the_requested_ids() {
    with_slurm("ok", || {
        let detail = scontrol_show_job("1001").unwrap();
        assert!(detail.stdout_file.unwrap().ends_with("/train.out"));
        assert_eq!(calls("scontrol"), [["show", "job", "1001", "-o"]]);

        let rt = Builder::new_current_thread().build().unwrap();
        let report = rt.block_on(cancel_jobs(Vec::new()));
        assert_eq!(report.confirmed, 0);
        assert!(report.errors.is_empty());
        assert!(calls("scancel").is_empty());
        let report = rt.block_on(cancel_jobs(vec!["1001".into(), "1002_3".into()]));
        assert_eq!(report.confirmed, 2);
        assert!(report.errors.is_empty());
        assert_eq!(calls("scancel"), [["1001", "1002_3"]]);
    });
}

#[test]
fn failed_commands_report_the_controller_error() {
    with_slurm("fail-all", || {
        let err = check_slurm_available().unwrap_err();
        assert_eq!(err.to_string(), "squeue --version: controller unavailable");
        assert!(scontrol_show_job("1001").is_none());
        assert_eq!(calls("scontrol").len(), 1);
        let rt = Builder::new_current_thread().build().unwrap();
        let err = rt
            .block_on(fetch_jobs(&QueryParams::default()))
            .unwrap_err();
        assert_eq!(err.to_string(), "squeue: controller unavailable");
        let err = rt.block_on(list_nodes()).unwrap_err();
        assert_eq!(err.to_string(), "sinfo: controller unavailable");
        let err = rt.block_on(list_qos()).unwrap_err();
        assert_eq!(err.to_string(), "sacctmgr: controller unavailable");
        let ids = (1001..1202).map(|id| id.to_string()).collect();
        let report = rt.block_on(cancel_jobs(ids));
        assert_eq!(report.confirmed, 0);
        assert_eq!(
            report.errors,
            [
                "Batch 1: scancel: controller unavailable",
                "Batch 2: scancel: controller unavailable",
            ]
        );
        assert_eq!(calls("scancel").len(), 2);
    });
}

#[test]
fn only_the_first_invocation_fails_when_requested() {
    with_slurm("fail-first-scancel", || {
        let rt = Builder::new_current_thread().build().unwrap();
        let out = rt
            .block_on(run_cmd("scancel", vec!["1001".into()]))
            .unwrap();
        assert_eq!(out.status.code(), Some(42));
        let report = rt.block_on(cancel_jobs(vec!["1002".into()]));
        assert_eq!(report.confirmed, 1);
        assert!(report.errors.is_empty());
        assert_eq!(calls("scancel"), [["1001"], ["1002"]]);
    });
}

#[test]
fn fail_first_rejects_exactly_one_concurrent_call() {
    use std::{io::pipe, process::Command};

    with_slurm("fail-first-scancel", || {
        let ids = [
            "1001", "1002", "1003", "1004", "1005", "1006", "1007", "1008",
        ];
        // Release all eight shells together by closing the pipe's only writer.
        let (reader, start) = pipe().unwrap();
        let children = ids.map(|id| {
            Command::new("/bin/sh")
                .args(["-c", "read -r go || :; exec scancel \"$1\"", "sh", id])
                .stdin(reader.try_clone().unwrap())
                .spawn()
                .unwrap()
        });
        drop(start);

        let mut codes = children.map(|mut child| child.wait().unwrap().code().unwrap());
        codes.sort_unstable();
        assert_eq!(codes, [0, 0, 0, 0, 0, 0, 0, 42]);
        let mut logged = calls("scancel");
        logged.sort_unstable();
        assert_eq!(logged, ids.map(|id| [id]));
    });
}

fn press(dashboard: &mut Dashboard, key: KeyEvent) -> String {
    send(dashboard, Signal::Keyboard(key))
}

/// Close the input channel after one signal so the event loop returns after
/// drawing the result, without sending an Esc that would dismiss the prompt.
fn send(dashboard: &mut Dashboard, signal: Signal) -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    dashboard.input.rx = rx;
    tx.send(signal).unwrap();
    drop(tx);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    let err = dashboard.run(&mut terminal).unwrap_err();
    assert_eq!(err.to_string(), "input worker thread stopped unexpectedly");
    terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}

fn wait_for_details(dashboard: &mut Dashboard) -> String {
    let start = std::time::Instant::now();
    loop {
        assert!(start.elapsed().as_secs() < 5, "details did not load");
        let screen = send(dashboard, Signal::Timer);
        if !screen.contains("Loading…") && !screen.contains("Refreshing…") {
            return screen;
        }
    }
}

#[test]
fn refreshing_details_follows_changed_script_and_log_paths() {
    use std::time::{Duration, Instant};

    with_slurm("changed-paths", || {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        for prefix in ["old", "new"] {
            for ext in ["sh", "out", "err"] {
                let name = format!("{prefix}.{ext}");
                fs::write(home.join(&name), &name).unwrap();
            }
        }
        save_layout(&VisibleWidgets {
            stderr: true,
            ..Default::default()
        })
        .unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.script.has_bat = false;
        dashboard.refresh_secs = 60;
        for (key, prefix) in [(KeyCode::Enter, "old"), (KeyCode::Char('r'), "new")] {
            press(&mut dashboard, key.into());
            wait_for_details(&mut dashboard);
            let deadline = Instant::now() + Duration::from_secs(5);
            while dashboard.stdout_widget.content != format!("{prefix}.out")
                || dashboard.stderr_widget.content != format!("{prefix}.err")
                || dashboard.script.body != format!("{prefix}.sh")
            {
                assert!(
                    Instant::now() < deadline,
                    "panels did not load {prefix} files"
                );
                std::thread::sleep(Duration::from_millis(10));
                send(&mut dashboard, Signal::Timer);
            }
        }
        assert_eq!(calls("scontrol"), [["show", "job", "1001", "-o"]; 2]);
    });
}

#[test]
fn enter_keeps_the_requested_job_when_a_refresh_changes_focus() {
    with_slurm("job-starts", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.table.advance();
        assert!(calls("sprio").is_empty());
        assert_eq!(calls("squeue").len(), 2);
        let loading = press(&mut dashboard, KeyCode::Enter.into());
        assert!(loading.contains("Job 1002 (Loading…)"));
        assert!(loading.contains("Loading job details"));
        dashboard
            .table
            .set_jobs(vec![dashboard.table.jobs[0].clone()]);
        let ready = wait_for_details(&mut dashboard);
        assert!(ready.contains("Job 1002 (as of last refresh)"));
        assert!(ready.contains("afterok:1001"));
        let fields = ready.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            fields.contains("Estimated start 2026-03-01T12:30:00"),
            "{fields}"
        );
        assert!(fields.contains("Priority factors 41823 (cpu)"));
        assert!(fields.contains("Age 1200"));
        assert!(fields.contains("Fair-share 29623"));
        assert!(fields.contains("Partition 10000"));
        let bottom = press(&mut dashboard, KeyCode::End.into());
        assert!(bottom.contains("/scratch/Smith Lab/preprocess.out"));
        assert!(!bottom.contains("afterok:1001"));
        press(&mut dashboard, KeyCode::Char(' ').into());
        assert!(dashboard.table.marked.is_empty());
        assert!(press(&mut dashboard, KeyCode::Home.into()).contains("afterok:1001"));
        assert_eq!(calls("scontrol"), [["show", "job", "1002", "-o"]]);

        let refreshing = press(&mut dashboard, KeyCode::Char('r').into());
        assert!(refreshing.contains("Job 1002 (Refreshing…)"));
        press(&mut dashboard, KeyCode::Char('r').into());
        let refreshed = wait_for_details(&mut dashboard);
        assert!(refreshed.contains("JobState RUNNING"), "{refreshed}");
        assert!(!refreshed.contains("afterok:1001"));
        assert!(!refreshed.contains("Estimated start") && !refreshed.contains("Priority factors"));
        assert_eq!(calls("scontrol"), [["show", "job", "1002", "-o"]; 2]);
        assert_eq!(
            &calls("squeue")[2..],
            [[
                "--start",
                "--jobs=1002",
                "--noheader",
                "--format",
                "%i|%A|%S"
            ]]
        );
        assert_eq!(
            calls("sprio"),
            [[
                "--jobs=1002",
                "--noheader",
                "--format",
                "%i|%r|%Y|%S|%A|%B|%F|%J|%P|%Q|%N|%T"
            ]]
        );
        let closed = press(&mut dashboard, KeyCode::Esc.into());
        assert!(!closed.contains("as of last refresh"));
        assert!(dashboard.alive);
    });
}

#[test]
fn pending_details_keep_the_estimate_when_sprio_is_unavailable() {
    with_slurm("fail-sprio", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.table.advance();
        press(&mut dashboard, KeyCode::Enter.into());
        let screen = wait_for_details(&mut dashboard);
        assert!(screen.contains("2026-03-01T12:30:00"));
        assert!(screen.contains("Not available on this cluster"));
        assert!(screen.contains("afterok:1001"));
    });
}

#[test]
fn pending_details_keep_priority_when_the_start_lookup_fails() {
    with_slurm("fail-start", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.table.advance();
        press(&mut dashboard, KeyCode::Enter.into());
        let screen = wait_for_details(&mut dashboard);
        assert!(screen.contains("41823 (cpu)"));
        assert!(screen.contains("Not available on this cluster"));
    });
}

#[test]
fn pending_details_keep_both_results_when_scontrol_fails() {
    with_slurm("fail-scontrol", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.table.advance();
        press(&mut dashboard, KeyCode::Enter.into());
        let screen = wait_for_details(&mut dashboard);
        assert!(screen.contains("2026-03-01T12:30:00"));
        assert!(screen.contains("41823 (cpu)"));
        assert!(screen.contains("Job details unavailable"));
    });
}

#[test]
fn pending_array_task_uses_its_numeric_id_for_sprio_without_a_start_time() {
    with_slurm("arrays", || {
        let mut dashboard = Dashboard::new().unwrap();
        let task = dashboard
            .table
            .jobs
            .iter_mut()
            .find(|job| job.job_id == "12345_7")
            .unwrap();
        task.state = JobState::Pending;
        press(&mut dashboard, KeyCode::Enter.into());
        let screen = wait_for_details(&mut dashboard);
        assert!(screen.contains("No estimate yet"), "{screen}");
        assert!(screen.contains("970 (gpu)"));
        assert!(screen.contains("gres/gpu=500"));
        assert_eq!(calls("squeue")[2][1], "--jobs=12345_7");
        assert_eq!(calls("sprio")[0][0], "--jobs=12349");
    });
}

#[test]
fn closing_before_a_timer_tick_discards_the_first_jobs_results() {
    with_slurm("ok", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.table.advance();
        press(&mut dashboard, KeyCode::Enter.into());
        press(&mut dashboard, KeyCode::Esc.into());
        dashboard.table.set_jobs(vec![Job {
            job_id: "12345_7".into(),
            state: JobState::Pending,
            ..Job::default()
        }]);
        press(&mut dashboard, KeyCode::Enter.into());
        let screen = wait_for_details(&mut dashboard);
        assert!(screen.contains("970 (gpu)"));
        assert!(!screen.contains("41823 (cpu)"));
        assert!(!screen.contains("2026-03-01T12:30:00"));
    });
}

#[test]
fn compressed_tasks_never_request_the_parent_priority_or_start_time() {
    with_slurm("arrays", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.table.advance();
        dashboard.table.advance();
        press(&mut dashboard, KeyCode::Enter.into());
        let screen = wait_for_details(&mut dashboard);
        assert!(screen.contains("Available for individual jobs and array tasks."));
        assert_eq!(calls("squeue").len(), 2);
        assert!(calls("sprio").is_empty());
    });
}

#[test]
fn failed_details_are_visible_and_reopening_uses_the_cached_failure() {
    with_slurm("fail-scontrol", || {
        let mut dashboard = Dashboard::new().unwrap();
        press(&mut dashboard, KeyCode::Enter.into());
        assert!(wait_for_details(&mut dashboard).contains("Job details unavailable"));
        press(&mut dashboard, KeyCode::Enter.into());
        assert!(press(&mut dashboard, KeyCode::Enter.into()).contains("Job details unavailable"));
        assert_eq!(calls("scontrol").len(), 1);
        assert_eq!(calls("squeue").len(), 2);
        assert!(calls("sprio").is_empty());
    });
}

#[test]
fn enter_on_an_array_group_or_an_empty_table_does_not_request_details() {
    with_slurm("arrays", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.table.toggle_arrays().unwrap();
        assert!(press(&mut dashboard, KeyCode::Enter.into()).contains("expand the array"));
        dashboard.table.set_jobs(Vec::new());
        assert!(press(&mut dashboard, KeyCode::Enter.into()).contains("No job selected"));
        assert!(calls("scontrol").is_empty());
        assert_eq!(calls("squeue").len(), 2);
        assert!(calls("sprio").is_empty());
    });
}

#[test]
fn dashboard_routes_arrow_keys_to_help_the_table_or_the_focused_panel() {
    use KeyCode::*;

    with_slurm("ok", || {
        let mut dashboard = Dashboard::new().unwrap();
        let help = press(&mut dashboard, Char('?').into());
        assert!(help.contains("Keybindings"));
        assert!(help.contains("Global"));
        let scrolled = press(&mut dashboard, Down.into());
        assert!(scrolled.contains("Keybindings"));
        assert!(!scrolled.contains("Global"));
        assert!(press(&mut dashboard, Up.into()).contains("Global"));
        let closed = press(&mut dashboard, Esc.into());
        assert!(!closed.contains("Keybindings"));
        assert_eq!(dashboard.table.tbl_state.selected(), Some(0));
        press(&mut dashboard, Down.into());
        assert_eq!(dashboard.table.tbl_state.selected(), Some(1));

        press(&mut dashboard, Tab.into());
        assert_eq!(dashboard.focus, FocusWidget::Script);
        press(&mut dashboard, Up.into());
        assert_eq!(dashboard.table.tbl_state.selected(), Some(1));
        press(&mut dashboard, KeyEvent::new(Up, KeyModifiers::SHIFT));
        assert_eq!(dashboard.table.tbl_state.selected(), Some(0));
        press(&mut dashboard, KeyEvent::new(Down, KeyModifiers::SHIFT));
        assert_eq!(dashboard.table.tbl_state.selected(), Some(1));
        assert_eq!(dashboard.focus, FocusWidget::Script);
        press(&mut dashboard, Esc.into());
        assert_eq!(dashboard.focus, FocusWidget::Table);
    });
}

#[test]
fn help_reaches_the_last_filter_shortcut_at_80x24_and_refits_after_resize() {
    use KeyCode::*;

    with_slurm("ok", || {
        let mut dashboard = Dashboard::new().unwrap();
        let top = press(&mut dashboard, Char('?').into());
        assert!(top.contains("Esc close"));
        assert!(!top.contains("Filter sidebar"));

        let bottom = press(&mut dashboard, PageDown.into());
        assert!(bottom.contains("Log / custom panels only"));
        assert!(bottom.contains("Toggle follow"));
        assert!(bottom.contains("Filter sidebar"));
        assert!(bottom.contains("Clear field / delete previous word"));
        assert!(bottom.contains("Apply edit and save filters"));
        assert!(bottom.contains("Esc close"));

        assert!(press(&mut dashboard, PageUp.into()).contains("Global"));
        assert!(press(&mut dashboard, End.into()).contains("Filter sidebar"));
        assert!(press(&mut dashboard, Home.into()).contains("Global"));
        press(&mut dashboard, End.into());
        let mut large = Terminal::new(TestBackend::new(120, 50)).unwrap();
        large.draw(|frame| dashboard.draw(frame)).unwrap();
        let resized = send(&mut dashboard, Signal::TermResize(80, 24));
        assert!(resized.contains("Global"));

        press(&mut dashboard, End.into());
        assert!(!press(&mut dashboard, Esc.into()).contains("Keybindings"));
        assert!(press(&mut dashboard, Char('?').into()).contains("Global"));
        assert!(!press(&mut dashboard, Char('?').into()).contains("Keybindings"));
    });
}

#[test]
fn deleting_custom_widgets_keeps_the_remaining_logs_and_focus() {
    use sqwatch::views::widget_selector::CustomWidgetDef;
    use std::{fs, io::Write, path::PathBuf, time::Duration};

    with_slurm("ok", || {
        let dir = PathBuf::from(std::env::var_os("HOME").unwrap());
        let files = ["a.log", "b.log", "c.log"];
        let mut layout = VisibleWidgets::default();
        for name in files {
            fs::write(dir.join(name), format!("{name}\n")).unwrap();
            layout.custom.push(CustomWidgetDef {
                title: name.into(),
                filename: name.into(),
                visible: true,
            });
        }
        save_layout(&layout).unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.table.jobs[0].work_dir = Some(dir.to_str().unwrap().into());
        dashboard.focus = FocusWidget::Custom(2);
        let ctrl = |ch| KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
        press(&mut dashboard, ctrl('w'));
        // Skip the four built-ins and a.log.
        for _ in 0..5 {
            press(&mut dashboard, KeyCode::Down.into());
        }

        let append_to_all = || {
            for name in files {
                let mut file = fs::OpenOptions::new()
                    .append(true)
                    .open(dir.join(name))
                    .unwrap();
                writeln!(file, "{name}").unwrap();
            }
        };
        let wait_for_logs = |dashboard: &mut Dashboard, names: &[&str], copies: usize| {
            assert_eq!(dashboard.custom_widgets.len(), names.len());
            let start = std::time::Instant::now();
            for (i, pane) in dashboard.custom_widgets.iter_mut().enumerate() {
                assert_eq!(pane.def_index, i);
                assert_eq!(pane.title, names[i]);
                assert_eq!(pane.filename, names[i]);
                let expected = format!("{}\n", names[i]).repeat(copies);
                while pane.content.len() < expected.len() && start.elapsed().as_secs() < 5 {
                    pane.poll_updates();
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert_eq!(pane.content, expected);
            }
        };
        wait_for_logs(&mut dashboard, &files, 1);
        press(&mut dashboard, KeyCode::Delete.into());
        assert_eq!(dashboard.custom_widgets[1].content, "c.log\n");
        assert_eq!(dashboard.focus, FocusWidget::Custom(1));
        append_to_all();
        wait_for_logs(&mut dashboard, &["a.log", "c.log"], 2);

        press(&mut dashboard, KeyCode::Up.into());
        press(&mut dashboard, ctrl('d'));
        assert_eq!(dashboard.custom_widgets[0].content, "c.log\nc.log\n");
        assert_eq!(dashboard.focus, FocusWidget::Custom(0));
        append_to_all();
        wait_for_logs(&mut dashboard, &["c.log"], 3);

        press(&mut dashboard, KeyCode::Delete.into());
        assert!(dashboard.custom_widgets.is_empty());
        assert_eq!(dashboard.focus, FocusWidget::Table);
    });
}

#[test]
fn split_keys_move_the_divider_and_save_it_with_the_layout() {
    with_slurm("ok", || {
        // A layout saved without a split still controls both panels at 80 columns.
        save_layout(&VisibleWidgets::default()).unwrap();
        let fields = [
            JobField::Id,
            JobField::WorkDir,
            JobField::Gres,
            JobField::TimeLeft,
        ];
        save_columns(&fields, &[]).unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        let width =
            |screen: String| screen.chars().skip(3 * 80).position(|c| c == '╗').unwrap() + 1;
        let resize = |ch| KeyEvent::from(KeyCode::Char(ch));
        assert_eq!(width(press(&mut dashboard, resize('['))), 60);
        assert_eq!(dashboard.visible_widgets.table_percent, None);
        assert!(dashboard.visible_widgets.stdout);
        assert_eq!(width(press(&mut dashboard, resize(']'))), 64);
        assert_eq!(width(press(&mut dashboard, resize('['))), 60);
        assert_eq!(width(press(&mut dashboard, resize(']'))), 64);
        for ch in ['w', 's'] {
            press(
                &mut dashboard,
                KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL),
            );
        }

        let mut restored = Dashboard::new().unwrap();
        assert_eq!(width(send(&mut restored, Signal::Timer)), 64);
        assert!(restored.visible_widgets.stdout);
        assert_eq!(restored.visible_fields, fields);
    });
}

#[test]
fn ctrl_s_applies_and_saves_the_user_being_edited() {
    with_slurm("ok", || {
        save_layout(&VisibleWidgets {
            filters: true,
            ..VisibleWidgets::default()
        })
        .unwrap();
        save_filters(&QueryParams {
            user: Some("old".into()),
            ..QueryParams::default()
        })
        .unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.focus = FocusWidget::Sidebar;
        dashboard.refresh_secs = 60; // Only the edit should trigger a refresh.
        assert!(dashboard.table.jobs.is_empty());
        let hints = press(&mut dashboard, KeyCode::Enter.into());
        assert!(hints.contains("Enter Apply"));
        assert!(hints.contains("Ctrl+S Save"));
        let ctrl = |ch| KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
        press(&mut dashboard, ctrl('u'));
        for ch in "alice".chars() {
            press(&mut dashboard, KeyCode::Char(ch).into());
        }
        press(&mut dashboard, ctrl('s'));
        assert!(!dashboard.filter_tree.is_editing());
        assert_eq!(dashboard.params.user.as_deref(), Some("alice"));
        assert_eq!(
            load_filters().unwrap().unwrap().user.as_deref(),
            Some("alice")
        );

        let start = std::time::Instant::now();
        while dashboard.table.jobs.is_empty() {
            assert!(start.elapsed().as_secs() < 5, "filter was not applied");
            send(&mut dashboard, Signal::Timer);
        }
        assert_eq!(dashboard.table.jobs.len(), 1);
        assert_eq!(dashboard.table.jobs[0].user, "alice");
        assert_eq!(dashboard.notice, "Filter settings saved");
    });
}

#[test]
fn ctrl_s_leaves_an_invalid_job_name_open_without_saving() {
    with_slurm("ok", || {
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.visible_widgets.filters = true;
        dashboard.focus = FocusWidget::Sidebar;
        for key in [KeyCode::Down, KeyCode::Enter, KeyCode::Char('[')] {
            press(&mut dashboard, key.into());
        }
        let save = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL);
        press(&mut dashboard, save);
        assert!(dashboard.filter_tree.is_editing());
        assert!(dashboard.params.name_pattern.is_none());
        assert!(load_filters().unwrap().is_none());
        assert!(dashboard.notice.contains("Invalid"));

        press(&mut dashboard, KeyCode::Backspace.into());
        press(&mut dashboard, KeyCode::Char('s').into());
        press(&mut dashboard, save);
        assert_eq!(
            load_filters().unwrap().unwrap().name_pattern.as_deref(),
            Some("s")
        );
    });
}

#[test]
fn ctrl_w_edits_a_saved_filter_only_while_typing() {
    with_slurm("ok", || {
        save_layout(&VisibleWidgets {
            filters: true,
            ..VisibleWidgets::default()
        })
        .unwrap();
        save_filters(&QueryParams {
            user: Some("alice bob".into()),
            ..QueryParams::default()
        })
        .unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        dashboard.focus = FocusWidget::Sidebar;
        let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let ctrl_w = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
        press(&mut dashboard, enter);
        press(&mut dashboard, ctrl_w);
        assert!(!dashboard.widget_sel.visible);
        assert_eq!(dashboard.params.user.as_deref(), Some("alice bob"));
        press(&mut dashboard, enter);
        assert_eq!(dashboard.params.user.as_deref(), Some("alice "));
        press(&mut dashboard, ctrl_w);
        assert!(dashboard.widget_sel.visible);
    });
}

#[test]
fn grouping_uses_filtered_rows_and_cancel_confirms_the_whole_array() {
    with_slurm("arrays", || {
        save_filters(&QueryParams {
            name_pattern: Some("^(train|other)$".into()),
            ..QueryParams::default()
        })
        .unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        assert_eq!(dashboard.table.jobs.len(), 3);
        assert!(!dashboard.params.columns().contains(&"%F"));
        assert!(!dashboard.params.columns().contains(&"%K"));
        let group = KeyEvent::from(KeyCode::Char('g'));
        let cancel = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL);
        let screen = press(&mut dashboard, group);
        assert!(screen.contains("2 rows · Arrays grouped"));
        assert!(screen.contains("12345  4994 tasks  1 RUNNING / 4993 PENDING"));
        assert!(screen.contains("P:4993  R:2  O:0"));
        assert!(screen.contains("12346"));
        assert!(dashboard.table.focused_job().is_none());
        assert!(!press(&mut dashboard, group).contains("Arrays grouped"));
        press(&mut dashboard, group);
        assert_eq!(calls("squeue").len(), 2); // --version and startup
        let prompt = press(&mut dashboard, cancel);
        assert!(prompt.contains("Cancel 1 whole array? (y/n)"));
        assert!(prompt.contains("Includes tasks hidden by filters."));
        press(&mut dashboard, KeyCode::Char('n').into());
        assert!(calls("scancel").is_empty());
        press(&mut dashboard, cancel);
        dashboard.table.set_jobs(Vec::new());
        let prompt = send(&mut dashboard, Signal::Timer);
        assert!(prompt.contains("whole array"));
        assert!(prompt.contains("12345"));
        press(&mut dashboard, KeyCode::Char('y').into());
        assert_eq!(calls("scancel"), [["12345"]]);
        assert!(calls("scontrol").iter().all(|args| args[2] != "12345"));
    });
}

#[test]
fn array_columns_work_without_id_or_state_and_task_marks_keep_their_scope() {
    with_slurm("arrays", || {
        let fields = [JobField::ArrayJobId, JobField::ArrayTaskId];
        save_columns(&fields, &[]).unwrap();
        let mut dashboard = Dashboard::new().unwrap();
        assert_eq!(dashboard.params.columns(), ["%F", "%K", "%i", "%T"]);
        let screen = press(&mut dashboard, KeyCode::Char(' ').into());
        assert!(screen.contains("Array"));
        assert!(screen.contains("Task"));
        assert!(screen.contains("8-5000%10"));
        assert_eq!(
            dashboard.table.jobs[0].array_job_id.as_deref(),
            Some("12345")
        );
        assert_eq!(dashboard.table.jobs[0].array_task_id.as_deref(), Some("7"));
        assert_eq!(dashboard.table.jobs[1].array_task_id, None);
        let screen = press(&mut dashboard, KeyCode::Char('g').into());
        assert!(screen.contains("Unmark array tasks"));
        let prompt = press(
            &mut dashboard,
            KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL),
        );
        assert!(prompt.contains("Cancel 1 selected job?"));
        assert!(prompt.contains("12345_7"));
        press(&mut dashboard, KeyCode::Char('y').into());
        assert_eq!(calls("scancel"), [["12345_7"]]);
    });
}

#[test]
fn cancellation_sends_all_previewed_batches_after_an_error() {
    with_slurm("fail-first-scancel", || {
        let mut dashboard = Dashboard::new().unwrap();
        let jobs = (90000..90500)
            .map(|id| Job {
                job_id: id.to_string(),
                ..Job::default()
            })
            .collect();
        dashboard.table.set_jobs(jobs);
        dashboard.table.mark_all();
        let ids = dashboard.table.marked_job_ids();
        let prompt = press(
            &mut dashboard,
            KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL),
        );
        assert!(prompt.contains("Cancel 500 selected jobs? (y/n)"));
        assert!(prompt.contains("90000, 90001, 90002, …"));
        assert!(calls("scancel").is_empty());

        // A refresh while the prompt is open must not change its targets.
        dashboard.table.set_jobs(Vec::new());
        let result = press(
            &mut dashboard,
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE),
        );
        assert_eq!(calls("scancel"), ids.chunks(200).collect::<Vec<_>>());
        assert!(result.contains("300 of 500 cancellations confirmed."));
        assert!(result.contains("Batch 1: scancel:"));
        assert!(result.contains("unavailable"));
    });
}

#[test]
fn only_a_confirmed_nonempty_selection_runs_scancel() {
    with_slurm("ok", || {
        let mut dashboard = Dashboard::new().unwrap();
        let cancel = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL);
        let yes = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE);
        assert!(press(&mut dashboard, cancel).contains("No jobs selected"));
        press(&mut dashboard, yes);
        dashboard.table.mark_all();
        let ids = dashboard.table.marked_job_ids();
        for dismiss in [KeyCode::Char('n'), KeyCode::Esc] {
            assert!(press(&mut dashboard, cancel).contains(&ids.join(", ")));
            press(&mut dashboard, KeyEvent::new(dismiss, KeyModifiers::NONE));
            press(&mut dashboard, yes);
        }
        assert!(calls("scancel").is_empty());
        press(&mut dashboard, cancel);
        assert!(press(&mut dashboard, yes).contains("Cancelled 3 job(s)"));
        assert_eq!(calls("scancel"), [ids]);
    });
}
