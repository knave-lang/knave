#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct BindingId(u32);

impl BindingId {
    pub const fn from_index(index: u32) -> Self {
        Self(index)
    }

    pub fn index(self) -> u32 {
        self.0
    }

    pub(super) fn at(index: usize) -> Self {
        #[cfg(test)]
        super::made_ids::MadeIds::count_one();
        Self(u32::try_from(index).expect("fewer than 2^32 bindings"))
    }
}
