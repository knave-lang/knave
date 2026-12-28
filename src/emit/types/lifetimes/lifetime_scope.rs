use super::hidden_borrows::HiddenBorrows;
use super::lifetime_names::LifetimeNames;
use super::outer_reference::OuterReference;

#[derive(Clone, Default)]
pub(in crate::emit) struct LifetimeScope {
    pub names: LifetimeNames,
    pub elided: Option<String>,
    pub hidden: HiddenBorrows,
    pub reserved: Vec<String>,
    pub outer_reference: Option<OuterReference>,
}

impl LifetimeScope {
    pub(in crate::emit) fn naming_elided(elided: Option<String>) -> Self {
        Self {
            elided,
            ..Self::default()
        }
    }
}
