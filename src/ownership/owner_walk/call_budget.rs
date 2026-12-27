use std::cell::Cell;

#[derive(Default)]
pub(super) struct CallBudget {
    followed: Cell<usize>,
}

impl CallBudget {
    pub(super) const MAXIMUM_FOLLOWED: usize = 1000;

    #[must_use]
    pub(super) fn take_call(&self) -> bool {
        let is_left = self.followed.get() < Self::MAXIMUM_FOLLOWED;
        if is_left {
            self.followed.set(self.followed.get() + 1);
        }
        is_left
    }

    #[cfg(test)]
    pub(super) fn followed(&self) -> usize {
        self.followed.get()
    }
}
