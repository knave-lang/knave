#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PointId(u32);

impl PointId {
    pub const ENTRY: Self = Self(0);

    pub fn new(index: usize) -> Self {
        Self(u32::try_from(index).expect("fewer than 2^32 points"))
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }
}
