#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChangeId(u32);

impl ChangeId {
    pub fn at(index: usize) -> Self {
        Self(u32::try_from(index).expect("a body has fewer than 2^32 layer changes"))
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }
}
