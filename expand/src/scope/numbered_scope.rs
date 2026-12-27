#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Scope(u32);

impl Scope {
    pub(super) const FIRST: Self = Self(0);

    pub(super) fn numbered(position: usize) -> Self {
        Self(u32::try_from(position).expect("a program makes fewer than 2^32 scopes"))
    }

    pub(super) fn position(self) -> usize {
        usize::try_from(self.0).expect("a scope number fits in usize")
    }
}
