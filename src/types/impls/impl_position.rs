#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImplPosition(usize);

impl ImplPosition {
    pub(in crate::types) fn all(count: usize) -> impl Iterator<Item = Self> {
        (0..count).map(Self)
    }

    pub fn index(self) -> usize {
        self.0
    }

    pub fn among<Implementation>(self, impls: &[Implementation]) -> &Implementation {
        &impls[self.0]
    }
}
