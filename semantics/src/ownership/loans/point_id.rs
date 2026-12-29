#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PointId(usize);

impl PointId {
    pub const ENTRY: Self = Self(0);

    pub fn new(index: usize) -> Self {
        Self(index)
    }

    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }

    pub fn index(self) -> usize {
        self.0
    }
}
