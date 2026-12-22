//! Shares work on many battles across the computer's threads.
//!
//! Where there's only one thread, the work is done in this one instead. WebAssembly has
//! no threads, so that's how the checker runs there.

use std::thread;

/// Does `work` on each item, sharing the items across threads, and gives the results in
/// the items' order.
///
/// # Panics
///
/// If `work` does.
pub fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = thread::available_parallelism().map_or(1, usize::from);
    if threads == 1 {
        return items.iter().map(work).collect();
    }
    let share = items.len().div_ceil(threads).max(1);
    let work = &work;
    thread::scope(|scope| {
        let workers: Vec<_> = items
            .chunks(share)
            .map(|items| scope.spawn(move || items.iter().map(work).collect::<Vec<_>>()))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a thread panicked"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_in_the_items_order() {
        let items: Vec<u32> = (0..100).collect();
        let doubled: Vec<u32> = items.iter().map(|n| n * 2).collect();
        assert_eq!(each(&items, |n| n * 2), doubled);
        assert!(each(&[] as &[u32], |n| *n).is_empty());
    }
}
