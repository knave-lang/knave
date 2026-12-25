#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PointId(usize);

impl PointId {
    pub const ENTRY: Self = Self(0);

    pub fn new(index: usize) -> Self {
        Self(index)
    }

    pub fn until(self, end: Self) -> impl Iterator<Item = Self> {
        (self.0..end.0).map(Self)
    }

    pub fn index(self) -> usize {
        self.0
    }
}
