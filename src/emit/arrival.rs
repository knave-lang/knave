use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Arrival {
    Now,
    Completed,
    Beside(usize),
    At(Moment),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Moment {
    depth: Reverse<usize>,
    position: usize,
}

impl Moment {
    pub(super) fn new(depth: usize, position: usize) -> Self {
        Self {
            depth: Reverse(depth),
            position,
        }
    }

    pub(super) fn depth(self) -> usize {
        self.depth.0
    }

    pub(super) fn position(self) -> usize {
        self.position
    }
}
