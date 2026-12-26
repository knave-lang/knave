#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShapeId(u32);

impl ShapeId {
    pub fn at(index: usize) -> Self {
        Self(u32::try_from(index).expect("a program has fewer than 2^32 loan shapes"))
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }
}
