use std::num::NonZeroUsize;
use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub struct ParallelMap {
    workers: usize,
}

struct Finished<Outcome> {
    index: usize,
    outcome: Outcome,
}

impl ParallelMap {
    pub fn on_every_core() -> Self {
        Self::on_workers(thread::available_parallelism().map_or(1, NonZeroUsize::get))
    }

    pub fn on_workers(workers: usize) -> Self {
        Self {
            workers: workers.max(1),
        }
    }

    pub fn outcomes_in_order<Item: Sync, Outcome: Send>(
        &self,
        items: &[Item],
        work: impl Fn(&Item) -> Outcome + Sync,
    ) -> Vec<Outcome> {
        let next = AtomicUsize::new(0);
        let mut finished: Vec<Finished<Outcome>> = thread::scope(|scope| {
            let workers: Vec<_> = (0..self.workers)
                .map(|_| scope.spawn(|| Self::work_until_done(items, &next, &work)))
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| {
                    worker
                        .join()
                        .unwrap_or_else(|payload| panic::resume_unwind(payload))
                })
                .collect()
        });
        finished.sort_by_key(|finished| finished.index);
        finished
            .into_iter()
            .map(|finished| finished.outcome)
            .collect()
    }

    fn work_until_done<Item, Outcome>(
        items: &[Item],
        next: &AtomicUsize,
        work: &impl Fn(&Item) -> Outcome,
    ) -> Vec<Finished<Outcome>> {
        let mut finished = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return finished;
            };
            finished.push(Finished {
                index,
                outcome: work(item),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::thread;
    use std::time::Duration;

    use super::ParallelMap;

    struct DelaysFixture;

    impl DelaysFixture {
        const LONGEST_FIRST: [u64; 4] = [60, 40, 20, 0];

        fn wait(milliseconds: &u64) -> u64 {
            thread::sleep(Duration::from_millis(*milliseconds));
            *milliseconds
        }
    }

    #[test]
    fn outcomes_keep_the_order_of_the_items() {
        let delays = DelaysFixture::LONGEST_FIRST;
        let map = ParallelMap::on_workers(delays.len());
        assert_eq!(map.outcomes_in_order(&delays, DelaysFixture::wait), delays);
    }

    #[test]
    fn each_worker_takes_an_item_at_the_same_time() {
        let items = [(); 3];
        let every_item_started = Barrier::new(items.len());
        let outcomes = ParallelMap::on_workers(items.len())
            .outcomes_in_order(&items, |()| every_item_started.wait().is_leader());
        assert_eq!(outcomes.iter().filter(|leads| **leads).count(), 1);
    }

    #[test]
    fn a_map_without_workers_still_does_the_work() {
        let outcomes = ParallelMap::on_workers(0).outcomes_in_order(&[1, 2, 3], |item| item * 2);
        assert_eq!(outcomes, [2, 4, 6]);
    }

    #[test]
    #[should_panic(expected = "the work failed")]
    fn a_panic_in_the_work_reaches_the_caller() {
        ParallelMap::on_workers(2).outcomes_in_order(&[()], |()| panic!("the work failed"));
    }
}
