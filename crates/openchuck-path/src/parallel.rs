// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deterministic parallel maps (NFR-06; architecture section 8; decision
//! records 0012 and 0015 item 4).
//!
//! Work is cut into chunks of a fixed size that never depends on the thread
//! count, each item is computed alone, and results come back in input order.
//! The work runs on the caller's rayon pool: the library spawns no threads of
//! its own, so the host's job manager decides how many there are.

use rayon::prelude::*;

/// Items per chunk. Fixed, so results never depend on the thread count.
pub const CHUNK: usize = 64;

/// `f` applied to every item, in input order, in parallel on the current
/// rayon pool.
pub fn map_in_order<T, U, F>(items: &[T], f: F) -> Vec<U>
where
    T: Sync,
    U: Send,
    F: Fn(&T) -> U + Sync,
{
    items
        .par_chunks(CHUNK)
        .map(|chunk| chunk.iter().map(&f).collect::<Vec<U>>())
        .collect::<Vec<Vec<U>>>()
        .into_iter()
        .flatten()
        .collect()
}

/// [`map_in_order`] for a few items of much work each, such as the passes of
/// axial finishing: each item may go to its own thread, where a chunk of
/// [`CHUNK`] would keep them all on one (issue #252). Each item is still
/// computed alone and the results come back in input order, so they never
/// depend on the thread count.
pub fn map_each_in_order<T, U, F>(items: &[T], f: F) -> Vec<U>
where
    T: Sync,
    U: Send,
    F: Fn(&T) -> U + Sync,
{
    items.par_iter().map(&f).collect()
}

/// Whether `f(k)` holds for some `k` in `0..n`, with the indices tried
/// `batch` at a time, each batch in parallel, and no batch after the first
/// that holds a hit. The answer is that of a plain `any` whatever the
/// thread count; only how many `k` were tried past the first hit depends on
/// `batch` (a fixed number, never the thread count, so the work is the same
/// on every machine).
pub fn any_in_batches<F>(n: usize, batch: usize, f: F) -> bool
where
    F: Fn(usize) -> bool + Sync,
{
    let batch = batch.max(1);
    let mut from = 0;
    while from < n {
        let upto = (from + batch).min(n);
        let ks: Vec<usize> = (from..upto).collect();
        if map_each_in_order(&ks, |&k| f(k)).into_iter().any(|hit| hit) {
            return true;
        }
        from = upto;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn req_nfr_04_req_gc_07_any_in_batches_answers_as_any_and_stops_after_the_batch_with_a_hit() {
        for n in [0usize, 1, 7, 8, 9, 40] {
            for hit in [None, Some(0), Some(5), Some(n.saturating_sub(1))] {
                let tried = AtomicUsize::new(0);
                let got = any_in_batches(n, 8, |k| {
                    tried.fetch_add(1, Ordering::Relaxed);
                    Some(k) == hit
                });
                let want = hit.is_some_and(|h| h < n);
                assert_eq!(got, want, "n {n} hit {hit:?}");
                let tried = tried.load(Ordering::Relaxed);
                match hit.filter(|h| *h < n) {
                    // The batch holding the hit is finished, no later one begun.
                    Some(h) => assert!(tried <= (h / 8 + 1) * 8 && tried > h, "{tried}"),
                    None => assert_eq!(tried, n),
                }
            }
        }
        // Whatever the pool.
        for threads in [1, 3] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            assert!(pool.install(|| any_in_batches(100, 8, |k| k == 77)));
            assert!(!pool.install(|| any_in_batches(100, 8, |k| k == 100)));
        }
    }
}
