use std::thread;

use crossbeam::channel::{Receiver, Sender, TryRecvError, unbounded};

use crate::backend::Job;
use crate::backend::query::{QueryParams, fetch_jobs};

type FetchResult = Result<Vec<Job>, String>;

/// Runs `squeue` in a background thread so the UI never blocks on job refreshes.
///
/// Rapid submissions are deduplicated: the worker drains the request channel
/// and only executes the most recent `QueryParams`. Results from any earlier
/// query already in progress are discarded before they reach the dashboard.
pub struct JobFetcher {
    request_tx: Sender<(u64, QueryParams)>,
    result_rx: Receiver<(u64, FetchResult)>,
    latest_request: u64,
    pub in_flight: bool,
}

impl Default for JobFetcher {
    fn default() -> Self {
        Self::new()
    }
}

impl JobFetcher {
    pub fn new() -> Self {
        let (req_tx, req_rx) = unbounded();
        let (res_tx, res_rx) = unbounded();

        thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();

            while let Ok(mut request) = req_rx.recv() {
                // Drain queued requests, keep only the latest
                while let Ok(newer) = req_rx.try_recv() {
                    request = newer;
                }
                let (id, params) = request;
                let result = match &rt {
                    Ok(rt) => rt.block_on(fetch_jobs(&params)).map_err(|e| e.to_string()),
                    Err(e) => Err(format!("job fetch worker failed to start: {e}")),
                };
                let _ = res_tx.send((id, result));
            }
        });

        Self {
            request_tx: req_tx,
            result_rx: res_rx,
            latest_request: 0,
            in_flight: false,
        }
    }

    /// Submit a job list fetch. Non-blocking.
    pub fn submit(&mut self, params: QueryParams) {
        self.latest_request += 1;
        let _ = self.request_tx.send((self.latest_request, params));
        self.in_flight = true;
    }

    /// Poll for a completed result. Returns `None` if nothing is ready.
    pub fn poll(&mut self) -> Option<FetchResult> {
        let result = loop {
            match self.result_rx.try_recv() {
                Ok((id, result)) if id == self.latest_request => break result,
                Ok(_) => continue,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => break Err("job fetch worker stopped".into()),
            }
        };
        self.in_flight = false;
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_query_can_finish_a_refresh() {
        let (request_tx, requests) = unbounded();
        let (results, result_rx) = unbounded();
        let mut fetcher = JobFetcher {
            request_tx,
            result_rx,
            latest_request: 0,
            in_flight: false,
        };
        let query = |user: &str| QueryParams {
            user: Some(user.into()),
            ..QueryParams::default()
        };

        for stale in [Ok(vec![Job::default()]), Err("old query failed".into())] {
            fetcher.submit(query("bob"));
            let (bob, _) = requests.try_recv().unwrap();
            fetcher.submit(query("alice"));
            let (alice, _) = requests.try_recv().unwrap();

            results.send((bob, stale)).unwrap();
            assert!(fetcher.poll().is_none());
            assert!(fetcher.in_flight);

            results.send((alice, Ok(Vec::new()))).unwrap();
            assert!(fetcher.poll().unwrap().unwrap().is_empty());
            assert!(!fetcher.in_flight);
        }
    }
}
