#![cfg(unix)]

mod support;

use sqwatch::{
    backend::{
        JobState,
        commands::{
            cancel_jobs, check_slurm_available, list_nodes, list_qos, run_cmd, scontrol_show_job,
        },
        query::{QueryParams, fetch_jobs},
    },
    dashboard::Dashboard,
};
use support::{calls, with_slurm};
use tokio::runtime::Builder;

#[test]
fn dashboard_loads_jobs_and_sidebar_from_slurm() {
    with_slurm("ok", || {
        let dashboard = Dashboard::new().unwrap();
        assert_eq!(dashboard.known_partitions, ["gpu", "cpu"]);
        assert_eq!(dashboard.known_nodes, ["node01", "node02"]);
        assert_eq!(dashboard.known_qos, ["normal", "high"]);
        assert_eq!(dashboard.table.jobs.len(), 3);
        assert_eq!(dashboard.table.jobs[0].job_id, "1001");
        assert_eq!(dashboard.table.jobs[1].state, JobState::Pending);
        let queue = calls("squeue");
        assert_eq!(queue.len(), 2);
        assert_eq!(queue[0], ["--version"]);
        assert_eq!(queue[1], dashboard.params.build_args());
        assert_eq!(calls("sacctmgr"), [["-n", "show", "qos", "format=name"]]);
        assert_eq!(calls("sinfo").len(), 2);
    });
}

#[test]
fn job_details_and_cancellation_use_the_requested_ids() {
    with_slurm("ok", || {
        let detail = scontrol_show_job("1001").unwrap();
        assert!(detail.stdout_file.unwrap().ends_with("/train.out"));
        assert_eq!(calls("scontrol"), [["show", "job", "1001", "-o"]]);

        let rt = Builder::new_current_thread().build().unwrap();
        rt.block_on(cancel_jobs(Vec::new())).unwrap();
        assert!(calls("scancel").is_empty());
        rt.block_on(cancel_jobs(vec!["1001".into(), "1002_3".into()]))
            .unwrap();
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
        assert!(rt.block_on(cancel_jobs(vec!["1001".into()])).is_err());
        assert_eq!(calls("scancel"), [["1001"]]);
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
        rt.block_on(cancel_jobs(vec!["1002".into()])).unwrap();
        assert_eq!(calls("scancel"), [["1001"], ["1002"]]);
    });
}
