//! Games in parallel (PLAN §4.2; league-spec §10.3 item 5). Every game has its own seed, so
//! the results do not depend on how many threads ran them or in what order they finished.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Run `f` over `jobs` on `threads` workers. The results are in job order.
pub fn par_map<J: Sync, R: Send>(jobs: &[J], threads: usize, f: impl Fn(&J) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let workers = threads.clamp(1, jobs.len().max(1));
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= jobs.len() {
                            return mine;
                        }
                        mine.push((i, f(&jobs[i])));
                    }
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().expect("a game worker panicked")).collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

/// Every core of this machine.
pub fn all_threads() -> usize {
    std::thread::available_parallelism().map_or(4, |x| x.get())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_in_job_order_for_any_thread_count() {
        let jobs: Vec<u64> = (0..97).collect();
        let want: Vec<u64> = jobs.iter().map(|x| x * x + 1).collect();
        for threads in [1, 2, 3, 8, 200] {
            assert_eq!(par_map(&jobs, threads, |x| x * x + 1), want);
        }
        assert!(par_map(&Vec::<u64>::new(), 4, |x| *x).is_empty());
    }
}
