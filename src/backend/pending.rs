use async_process::Command;

pub(crate) struct Start {
    /// Numeric ID accepted by sprio, even for an array task like 123_7.
    pub id: u32,
    pub time: Option<String>,
}

pub(crate) struct Priority {
    pub partition: String,
    pub total: u64,
    pub factors: Vec<(&'static str, String)>,
}

async fn query(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .kill_on_drop(true)
        .output()
        .await
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(crate) async fn start(job_id: &str) -> Option<Start> {
    let output = query(
        "squeue",
        &[
            "--start",
            &format!("--jobs={job_id}"),
            "--noheader",
            "--format",
            "%i|%A|%S",
        ],
    )
    .await?;
    parse_start(job_id, &output)
}

fn parse_start(job_id: &str, output: &str) -> Option<Start> {
    output.lines().find_map(|line| {
        let mut cols = line.splitn(3, '|').map(str::trim);
        if cols.next()? != job_id {
            return None;
        }
        let id = cols.next()?.parse().ok()?;
        let value = cols.next()?;
        let time = match value.to_ascii_uppercase().as_str() {
            "" | "N/A" | "NONE" | "UNKNOWN" | "NOT_SET" | "(NULL)" => None,
            _ => Some(value.to_owned()),
        };
        Some(Start { id, time })
    })
}

const FACTORS: [(&str, &str); 9] = [
    ("%S", "Site"),
    ("%A", "Age"),
    ("%B", "Association"),
    ("%F", "Fair-share"),
    ("%J", "Job size"),
    ("%P", "Partition"),
    ("%Q", "QoS"),
    ("%N", "Nice adjustment"),
    ("%T", "TRES"),
];

pub(crate) async fn priorities(id: u32) -> Vec<Priority> {
    let mut format = String::from("%i|%r|%Y");
    for (code, _) in FACTORS {
        format.push('|');
        format.push_str(code);
    }
    let output = query(
        "sprio",
        &[&format!("--jobs={id}"), "--noheader", "--format", &format],
    )
    .await
    .unwrap_or_default();
    output
        .lines()
        .filter_map(|line| parse_priority(id, line))
        .collect()
}

fn parse_priority(id: u32, line: &str) -> Option<Priority> {
    let mut cols = line.split('|').map(str::trim);
    if cols.next()?.parse::<u32>().ok()? != id {
        return None;
    }
    let partition = cols.next()?.to_owned();
    let total = cols.next()?.parse().ok()?;
    let mut factors = Vec::new();
    for (_, label) in FACTORS {
        let value = cols.next()?;
        if !value.is_empty() {
            factors.push((label, value.to_owned()));
        }
    }
    Some(Priority {
        partition,
        total,
        factors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_matches_the_exact_task_and_keeps_its_id_without_an_estimate() {
        for value in ["Unknown", "N/A", "", "None"] {
            let output = format!("9_1|10|2026-03-01T10:00:00\n9_2|11|{value}");
            let start = parse_start("9_2", &output).unwrap();
            assert_eq!(start.id, 11);
            assert!(start.time.is_none());
            assert!(parse_start("9_3", &output).is_none());
        }
    }

    #[test]
    fn sprio_skips_other_jobs_and_incomplete_rows_and_keeps_signed_adjustments() {
        let line = "11|gpu|130|0|10|0|0|0|100|0|-20|";
        assert!(parse_priority(10, line).is_none());
        assert!(parse_priority(11, "11|gpu|130|0").is_none());
        assert!(parse_priority(11, "PriorityType is not multifactor").is_none());
        let priority = parse_priority(11, line).unwrap();
        assert!(
            priority
                .factors
                .contains(&("Nice adjustment", "-20".into()))
        );
        assert!(priority.factors.contains(&("Fair-share", "0".into())));
        assert!(!priority.factors.iter().any(|(name, _)| *name == "TRES"));
    }
}
