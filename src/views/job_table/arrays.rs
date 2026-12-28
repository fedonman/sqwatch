use std::collections::HashMap;

use crate::backend::{Job, JobState};

/// %F alone cannot identify an array. It also contains the job ID for ordinary
/// jobs. The always-fetched %i supplies the same parent and index when the
/// optional Array and Task columns are hidden.
fn member(job: &Job) -> Option<(&str, &str)> {
    let (parent, index) = job.job_id.split_once('_')?;
    let id = job.array_job_id.as_deref().unwrap_or(parent);
    if id != parent || id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !index.starts_with('[') && index.parse::<u32>().is_err() {
        return None;
    }
    Some((id, job.array_task_id.as_deref().unwrap_or(index)))
}

/// Count a compressed index list arithmetically. An ellipsis, an incomplete
/// bracket or an unfamiliar expression makes the count unknown.
fn task_count(task: &str) -> Option<u64> {
    let mut list = match task.strip_prefix('[') {
        Some(inner) => inner.strip_suffix(']')?,
        None => task,
    };
    if let Some((indices, limit)) = list.split_once('%') {
        limit.parse::<std::num::NonZeroU32>().ok()?;
        list = indices;
    }
    let mut previous = None;
    let mut count = 0u64;
    for part in list.split(',') {
        let (first, last, step) = if let Some((first, range)) = part.split_once('-') {
            let (last, step) = range.split_once(':').unwrap_or((range, "1"));
            (first, last, step)
        } else {
            (part, part, "1")
        };
        let first = first.parse::<u32>().ok()?;
        let last = last.parse::<u32>().ok()?;
        let step = step.parse::<u32>().ok()?;
        if previous.is_some_and(|prev| first <= prev) {
            return None;
        }
        count += u64::from(last.checked_sub(first)?.checked_div(step)?) + 1;
        previous = Some(last);
    }
    Some(count)
}

pub(super) struct ArraySummary {
    pub id: String,
    states: Vec<(JobState, Option<u64>)>,
}

impl ArraySummary {
    fn add(&mut self, state: JobState, count: Option<u64>) {
        if let Some((_, total)) = self.states.iter_mut().find(|(s, _)| *s == state) {
            *total = total.zip(count).map(|(a, b)| a + b);
        } else {
            self.states.push((state, count));
        }
    }

    pub fn label(&self, width: u16) -> String {
        let number = |n: Option<u64>| n.map_or_else(|| "?".into(), |n| n.to_string());
        let total = self.states.iter().map(|(_, n)| *n).sum::<Option<u64>>();
        let noun = if total == Some(1) { "task" } else { "tasks" };
        let label = |compact: bool| {
            let states = self
                .states
                .iter()
                .map(|(state, n)| {
                    let name = if compact {
                        state.short().into()
                    } else {
                        state.to_string()
                    };
                    format!("{} {name}", number(*n))
                })
                .collect::<Vec<_>>()
                .join(" / ");
            format!("{}  {} {noun}  {states}", self.id, number(total))
        };
        let full = label(false);
        if full.len() > usize::from(width) {
            label(true)
        } else {
            full
        }
    }
}

/// Keep the queue in its original order, with just an index for each plain row.
pub(super) enum JobRow {
    Job(usize),
    Array(Box<ArraySummary>),
}

impl JobRow {
    pub fn key<'a>(&'a self, jobs: &'a [Job]) -> (&'a str, bool) {
        match self {
            Self::Job(i) => (&jobs[*i].job_id, false),
            Self::Array(array) => (&array.id, true),
        }
    }

    pub fn parent<'a>(&'a self, jobs: &'a [Job]) -> Option<&'a str> {
        match self {
            Self::Job(i) => member(&jobs[*i]).map(|(id, _)| id),
            Self::Array(array) => Some(&array.id),
        }
    }
}

/// Count tasks for the status bar in the same pass that builds the rows.
pub(super) fn rows(jobs: &[Job], grouped: bool) -> (Vec<JobRow>, [Option<u64>; 3]) {
    let mut rows = Vec::with_capacity(if grouped { 0 } else { jobs.len() });
    let mut counts = [Some(0); 3];
    let mut positions = HashMap::new();
    for (i, job) in jobs.iter().enumerate() {
        let array = member(job);
        let count = array.map_or(Some(1), |(_, task)| task_count(task));
        let bucket = match job.state {
            JobState::Pending => &mut counts[0],
            JobState::Running => &mut counts[1],
            _ => &mut counts[2],
        };
        *bucket = bucket.zip(count).map(|(a, b)| a + b);

        let Some((id, _)) = array.filter(|_| grouped) else {
            rows.push(JobRow::Job(i));
            continue;
        };
        let position = positions.entry(id).or_insert_with(|| {
            rows.push(JobRow::Array(Box::new(ArraySummary {
                id: id.into(),
                states: Vec::new(),
            })));
            rows.len() - 1
        });
        if let JobRow::Array(array) = &mut rows[*position] {
            array.add(job.state, count);
        }
    }
    (rows, counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_indices_ranges_strides_and_concurrency_limits() {
        assert_eq!(task_count("0"), Some(1));
        assert_eq!(task_count("[8-5000]"), Some(4993));
        assert_eq!(task_count("0-10:2,13,16-19%4"), Some(11));
        assert_eq!(task_count("[0-4000000000:2%20]"), Some(2_000_000_001));
        for invalid in [
            "",
            "[1-8",
            "[1,2,...]",
            "1-5:0",
            "7-2",
            "0-2,2-3",
            "1%?",
            "0-5000000000",
        ] {
            assert_eq!(task_count(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn truncated_indices_leave_other_state_counts_intact() {
        let job = |id: &str, state| Job {
            job_id: id.into(),
            state,
            ..Job::default()
        };
        let jobs = [
            job("55_1", JobState::Running),
            job("55_[2-7,9,...]", JobState::Pending),
            job("55_8", JobState::Running),
        ];
        let (rows, counts) = rows(&jobs, true);
        assert_eq!(counts, [None, Some(2), Some(0)]);
        let [JobRow::Array(group)] = rows.as_slice() else {
            panic!("expected one array")
        };
        assert_eq!(group.label(55), "55  ? tasks  2 RUNNING / ? PENDING");
    }
}
