use std::num::NonZeroU32;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Scope(NonZeroU32);

impl Scope {
    pub(super) const FIRST: Self = Self(NonZeroU32::MIN);

    pub(super) fn numbered(position: usize) -> Self {
        let offset = u32::try_from(position).ok();
        let number = offset.and_then(|offset| Self::FIRST.0.checked_add(offset));
        Self(number.expect("a program makes fewer than 2^32 scopes"))
    }

    pub(super) fn position(self) -> usize {
        let offset = self.0.get() - Self::FIRST.0.get();
        usize::try_from(offset).expect("a scope number fits in usize")
    }
}
