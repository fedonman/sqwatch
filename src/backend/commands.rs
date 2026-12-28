use async_process::{Command, Output};
use color_eyre::Result;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

/// A key in `scontrol` output: a word ending in `=`, at the start of the text
/// or after whitespace. Everything up to the next key is the value.
static SCONTROL_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\s)([A-Za-z][A-Za-z0-9_:/]*)=").unwrap());

pub fn check_slurm_available() -> Result<()> {
    use std::process::Command as StdCommand;
    match StdCommand::new("squeue").arg("--version").output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            color_eyre::eyre::bail!(failure_message("squeue --version", &out));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            color_eyre::eyre::bail!(
                "SLURM tools not found.\n\
                 Please ensure squeue, sinfo, and other SLURM utilities \
                 are installed and available in your PATH."
            );
        }
        Err(e) => {
            color_eyre::eyre::bail!("Failed to run squeue: {}", e);
        }
    }
}

pub async fn run_cmd(program: &str, args: Vec<String>) -> Result<Output> {
    let out = Command::new(program).args(args).output().await?;
    Ok(out)
}

/// What a command printed when it exited non-zero, or its exit status when it
/// printed nothing.
fn failure_message(program: &str, out: &Output) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let detail = stderr.trim();
    if detail.is_empty() {
        format!("{} exited with {}", program, out.status)
    } else {
        format!("{}: {}", program, detail)
    }
}

/// Run a command and collect its non-empty output lines. A non-zero exit is an
/// error rather than an empty list, so an unreachable controller cannot be
/// mistaken for a cluster that has none of whatever was asked for.
async fn collect_lines(program: &str, args: Vec<String>) -> Result<Vec<String>> {
    let out = run_cmd(program, args)
        .await
        .map_err(|e| color_eyre::eyre::eyre!("failed to run {}: {}", program, e))?;

    if !out.status.success() {
        color_eyre::eyre::bail!(failure_message(program, &out));
    }

    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

/// Parsed result of `scontrol show job <id> -o`.
#[derive(Clone)]
pub struct JobDetail {
    pub stdout_file: Option<String>,
    pub stderr_file: Option<String>,
    pub command: Option<String>,
    pub work_dir: Option<String>,
    pub all: HashMap<String, String>,
}

/// Run `scontrol show job <id> -o` and parse the key=value output.
pub fn scontrol_show_job(job_id: &str) -> Option<JobDetail> {
    use std::process::Command as StdCommand;

    let output = StdCommand::new("scontrol")
        .args(["show", "job", job_id, "-o"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let raw = String::from_utf8_lossy(&output.stdout);
    let kv = parse_scontrol_kv(&raw);

    Some(JobDetail {
        stdout_file: kv.get("StdOut").cloned(),
        stderr_file: kv.get("StdErr").cloned(),
        command: kv.get("Command").cloned(),
        work_dir: kv.get("WorkDir").cloned(),
        all: kv,
    })
}

/// Parse scontrol's space-separated `Key=Value` output into a map.
///
/// Values run from the `=` to the start of the next key rather than to the
/// next space, so paths containing spaces survive.
pub fn parse_scontrol_kv(text: &str) -> HashMap<String, String> {
    let keys: Vec<_> = SCONTROL_KEY.captures_iter(text).collect();
    let mut out = HashMap::with_capacity(keys.len());

    for (i, cap) in keys.iter().enumerate() {
        let name = cap.get(1).expect("key group always matches");
        let value_start = cap.get(0).expect("whole match").end();
        let value_end = match keys.get(i + 1) {
            Some(next) => next.get(1).expect("key group always matches").start(),
            None => text.len(),
        };
        out.insert(
            name.as_str().to_string(),
            text[value_start..value_end].trim().to_string(),
        );
    }

    out
}

#[derive(Debug, Default)]
pub struct CancelReport {
    /// IDs in successful batches. A failed batch may still cancel some jobs.
    pub confirmed: usize,
    pub errors: Vec<String>,
}

pub async fn cancel_jobs(job_ids: Vec<String>) -> CancelReport {
    let mut report = CancelReport::default();
    for (i, batch) in job_ids.chunks(200).enumerate() {
        let error = match run_cmd("scancel", batch.to_vec()).await {
            Ok(out) if out.status.success() => {
                report.confirmed += batch.len();
                continue;
            }
            Ok(out) => failure_message("scancel", &out),
            Err(e) => format!("failed to run scancel: {e}"),
        };
        report.errors.push(format!("Batch {}: {error}", i + 1));
    }
    report
}

pub async fn list_partitions() -> Result<Vec<String>> {
    collect_lines("sinfo", vec!["-h".into(), "-o".into(), "%R".into()]).await
}

pub async fn list_nodes() -> Result<Vec<String>> {
    let mut nodes = collect_lines(
        "sinfo",
        vec!["-h".into(), "-N".into(), "-o".into(), "%N".into()],
    )
    .await?;
    nodes.sort();
    nodes.dedup();
    Ok(nodes)
}

pub async fn list_qos() -> Result<Vec<String>> {
    collect_lines(
        "sacctmgr",
        vec![
            "-n".into(),
            "-P".into(),
            "show".into(),
            "qos".into(),
            "format=name".into(),
        ],
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One line of `scontrol show job -o`, with a space in three of the paths.
    const SPACED: &str = "JobId=42 JobName=my job UserId=me(1000) JobState=RUNNING \
StdOut=/home/me/my logs/out.txt StdErr=/home/me/my logs/err.txt \
WorkDir=/scratch/Smith Lab Command=/home/me/run.sh";

    #[test]
    fn keeps_paths_that_contain_spaces() {
        let kv = parse_scontrol_kv(SPACED);
        assert_eq!(kv.get("StdOut").unwrap(), "/home/me/my logs/out.txt");
        assert_eq!(kv.get("StdErr").unwrap(), "/home/me/my logs/err.txt");
        assert_eq!(kv.get("WorkDir").unwrap(), "/scratch/Smith Lab");
        assert_eq!(kv.get("JobName").unwrap(), "my job");
    }

    #[test]
    fn keeps_reading_after_a_value_with_a_space() {
        let kv = parse_scontrol_kv(SPACED);
        assert_eq!(kv.get("JobId").unwrap(), "42");
        assert_eq!(kv.get("JobState").unwrap(), "RUNNING");
        assert_eq!(kv.get("Command").unwrap(), "/home/me/run.sh");
    }

    #[test]
    fn parses_ordinary_output_unchanged() {
        let kv = parse_scontrol_kv("JobId=7 Partition=gpu NumCPUs=4 Priority=41823");
        assert_eq!(kv.get("JobId").unwrap(), "7");
        assert_eq!(kv.get("Partition").unwrap(), "gpu");
        assert_eq!(kv.get("NumCPUs").unwrap(), "4");
        assert_eq!(kv.get("Priority").unwrap(), "41823");
        assert_eq!(kv.len(), 4);
    }

    #[test]
    fn keeps_keys_that_carry_a_colon() {
        let kv = parse_scontrol_kv("TresPerNode=gres:gpu:2 MinMemoryNode=8G");
        assert_eq!(kv.get("TresPerNode").unwrap(), "gres:gpu:2");
        assert_eq!(kv.get("MinMemoryNode").unwrap(), "8G");
    }

    #[test]
    fn an_empty_value_stays_empty() {
        let kv = parse_scontrol_kv("Comment= JobId=1");
        assert_eq!(kv.get("Comment").unwrap(), "");
        assert_eq!(kv.get("JobId").unwrap(), "1");
    }

    #[test]
    fn a_multi_line_response_is_read_to_the_end() {
        let kv = parse_scontrol_kv("JobId=1 WorkDir=/a b\nJobId=2 WorkDir=/c d\n");
        assert_eq!(kv.get("JobId").unwrap(), "2");
        assert_eq!(kv.get("WorkDir").unwrap(), "/c d");
    }

    #[test]
    fn no_keys_gives_an_empty_map() {
        assert!(parse_scontrol_kv("").is_empty());
        assert!(parse_scontrol_kv("slurm_load_jobs error: Invalid job id").is_empty());
    }

    /// `collect_lines` is exercised through `sh`, so these only run on unix.
    #[cfg(unix)]
    mod collect_lines {
        use super::*;

        fn block_on<F: std::future::Future>(fut: F) -> F::Output {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(fut)
        }

        fn sh(script: &str) -> Result<Vec<String>> {
            block_on(collect_lines("sh", vec!["-c".into(), script.into()]))
        }

        #[test]
        fn collects_the_non_empty_output_lines() {
            let lines = sh("printf 'gpu\\n\\n  cpu  \\n'").unwrap();
            assert_eq!(lines, vec!["gpu", "cpu"]);
        }

        #[test]
        fn a_non_zero_exit_is_an_error_not_an_empty_list() {
            let err =
                sh("echo 'slurm_load_partitions: Unable to contact slurm controller' >&2; exit 1")
                    .unwrap_err();
            assert!(
                err.to_string()
                    .contains("Unable to contact slurm controller"),
                "error was {}",
                err
            );
        }

        #[test]
        fn a_silent_failure_reports_the_exit_status() {
            let err = sh("exit 2").unwrap_err();
            assert!(err.to_string().contains("exited with"), "error was {}", err);
        }

        #[test]
        fn a_cluster_with_nothing_to_list_is_still_ok() {
            assert_eq!(sh("true").unwrap(), Vec::<String>::new());
        }

        #[test]
        fn a_missing_command_is_an_error() {
            let err = block_on(collect_lines("sqwatch-no-such-command", Vec::new())).unwrap_err();
            assert!(
                err.to_string().contains("failed to run"),
                "error was {}",
                err
            );
        }
    }
}
