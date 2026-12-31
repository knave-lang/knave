use std::cell::Cell;

thread_local! {
    static MADE_IDS: Cell<usize> = const { Cell::new(0) };
}

pub(super) struct MadeIds;

impl MadeIds {
    pub(super) fn count_one() {
        MADE_IDS.with(|made| made.set(made.get() + 1));
    }

    pub(super) fn total() -> usize {
        MADE_IDS.with(Cell::get)
    }
}
