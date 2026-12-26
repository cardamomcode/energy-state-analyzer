//! # Parallel
//!
//! Doing the same work for many items on every processor the run may use, with the results in
//! the order of the items.

use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// The stack of a thread started here, in bytes.
///
/// decision: the usual size of the main thread's stack on Linux and macOS, and not the smaller
/// one a new thread gets otherwise. Every file of a scan with several files is analyzed on a
/// stack of this size, whatever the platform and whatever stack the main thread has.
const STACK_BYTES: usize = 8 * 1024 * 1024;

/// How many threads share `count` items: one per processor the run may use, and no more than
/// there are items.
///
/// invariant: one where the number of processors is unknown, as in a WASI build, which has no
/// threads; the items are then worked through on the calling thread alone.
fn threads_for(count: usize) -> usize {
    thread::available_parallelism()
        .map_or(1, usize::from)
        .min(count)
}

/// Take items until none is left, and return what `work` made of each with the item's index.
fn work_through<T, R>(
    items: &[T],
    next: &AtomicUsize,
    work: &(impl Fn(&T) -> R + Sync),
) -> Vec<(usize, R)> {
    let mut done = Vec::new();
    loop {
        let index = next.fetch_add(1, Ordering::Relaxed);
        let Some(item) = items.get(index) else {
            return done;
        };
        done.push((index, work(item)));
    }
}

/// What `work` makes of each item, in the order of the items.
///
/// invariant: `work` runs exactly once for every item, also for those after one it failed on:
/// the caller decides what a failure ends. The result does not depend on how many threads ran.
/// invariant: with several threads, the calling thread works only when none could be started,
/// so every item is worked on with the same size of stack, and a thread that cannot be started
/// costs speed and nothing else.
/// invariant: a panic in `work` is raised again on the calling thread, once the other threads
/// have finished.
///
/// decision: threads take the next item from a shared counter and not a fixed share of the
/// list, because files differ in size by orders of magnitude and a share of large ones would
/// keep one thread busy after the others are done.
pub fn map_in_order<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = threads_for(items.len());
    if threads <= 1 {
        return items.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let (next, work) = (&next, &work);
    let mut indexed: Vec<(usize, R)> = thread::scope(|scope| {
        let started: Vec<_> = (0..threads)
            .filter_map(|_| {
                thread::Builder::new()
                    .stack_size(STACK_BYTES)
                    .spawn_scoped(scope, move || work_through(items, next, work))
                    .ok()
            })
            .collect();
        let mut done = if started.is_empty() {
            work_through(items, next, work)
        } else {
            Vec::new()
        };
        for thread in started {
            match thread.join() {
                Ok(more) => done.extend(more),
                Err(panicked) => panic::resume_unwind(panicked),
            }
        }
        done
    });
    indexed.sort_unstable_by_key(|(index, _)| *index);
    indexed.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn results_come_in_the_order_of_the_items() {
        let items: Vec<usize> = (0..1000).collect();
        // Early items take longest, so they finish after later ones wherever threads run.
        let doubled = map_in_order(&items, |item| {
            if *item < 8 {
                thread::sleep(std::time::Duration::from_millis(5));
            }
            item * 2
        });
        assert_eq!(
            doubled,
            items.iter().map(|item| item * 2).collect::<Vec<_>>()
        );
    }

    #[test]
    fn every_item_is_worked_on_once() {
        let items: Vec<usize> = (0..500).collect();
        let seen = Mutex::new(Vec::new());
        map_in_order(&items, |item| seen.lock().unwrap().push(*item));
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen.len(), items.len());
        assert_eq!(seen.into_iter().collect::<HashSet<_>>().len(), items.len());
    }

    #[test]
    fn no_item_yields_nothing_and_one_item_stays_on_the_calling_thread() {
        assert!(map_in_order(&[] as &[usize], |item| *item).is_empty());
        let caller = thread::current().id();
        assert_eq!(map_in_order(&[7], |_| thread::current().id()), [caller]);
    }

    #[test]
    fn several_items_are_worked_on_away_from_the_calling_thread() {
        let items: Vec<usize> = (0..200).collect();
        // With one processor there is no other thread to work on.
        if threads_for(items.len()) > 1 {
            let caller = thread::current().id();
            let workers = map_in_order(&items, |_| thread::current().id());
            assert!(workers.iter().all(|worker| *worker != caller));
        }
    }

    #[test]
    fn never_more_threads_than_items() {
        assert_eq!(threads_for(0), 0);
        assert_eq!(threads_for(1), 1);
        assert!(threads_for(1000) >= 1);
    }
}
