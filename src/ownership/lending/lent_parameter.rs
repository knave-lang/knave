use rustc_hash::FxHashSet;

use super::parameter_place::ParameterPlace;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::functions::ParamMode;

pub struct LentParameter {
    modes: Vec<ParamMode>,
    pub lenders: Vec<Lender>,
}

pub struct Lender {
    pub parameter: BindingId,
    pub takers: FxHashSet<ParameterPlace>,
}

impl Lender {
    pub fn lends_to(&self, function: BindingId) -> bool {
        self.takers.iter().any(|taker| taker.function == function)
    }
}

impl LentParameter {
    pub fn new(modes: Vec<ParamMode>, lenders: Vec<Lender>) -> Self {
        Self { modes, lenders }
    }

    pub fn borrow(&self) -> Option<ReferenceKind> {
        let only_reads = |mode: &ParamMode| matches!(mode, ParamMode::Copy | ParamMode::Ref);
        if !self.modes.is_empty() && self.modes.iter().all(only_reads) {
            Some(ReferenceKind::Shared)
        } else {
            self.mutable_borrow()
        }
    }

    pub fn mutable_borrow(&self) -> Option<ReferenceKind> {
        let takes_a_borrow = |mode: &ParamMode| matches!(mode, ParamMode::Ref | ParamMode::Mut);
        (!self.modes.is_empty() && self.modes.iter().all(takes_a_borrow))
            .then_some(ReferenceKind::Mutable)
    }
}

#[cfg(test)]
mod tests {
    use super::LentParameter;
    use crate::core::ReferenceKind;
    use crate::ownership::functions::ParamMode;

    #[test]
    fn functions_that_only_read_share_one_borrow() {
        let borrow = LentParameter::new(vec![ParamMode::Copy, ParamMode::Ref], Vec::new()).borrow();
        assert_eq!(borrow, Some(ReferenceKind::Shared));
    }

    #[test]
    fn a_function_that_changes_its_argument_needs_a_mutable_borrow() {
        let borrow = LentParameter::new(vec![ParamMode::Ref, ParamMode::Mut], Vec::new()).borrow();
        assert_eq!(borrow, Some(ReferenceKind::Mutable));
    }

    #[test]
    fn a_copied_and_a_changed_argument_share_no_borrow() {
        let borrow = LentParameter::new(vec![ParamMode::Copy, ParamMode::Mut], Vec::new()).borrow();
        assert_eq!(borrow, None);
    }

    #[test]
    fn a_function_that_owns_its_argument_takes_no_borrow() {
        let borrow = LentParameter::new(vec![ParamMode::Ref, ParamMode::Own], Vec::new()).borrow();
        assert_eq!(borrow, None);
    }

    #[test]
    fn no_function_needs_no_borrow() {
        assert_eq!(LentParameter::new(vec![], Vec::new()).borrow(), None);
    }

    #[test]
    fn functions_that_only_read_can_share_a_mutable_borrow() {
        let lent = LentParameter::new(vec![ParamMode::Ref], Vec::new());
        assert_eq!(lent.mutable_borrow(), Some(ReferenceKind::Mutable));
    }

    #[test]
    fn a_function_that_copies_its_argument_takes_no_mutable_borrow() {
        let lent = LentParameter::new(vec![ParamMode::Ref, ParamMode::Copy], Vec::new());
        assert_eq!(lent.mutable_borrow(), None);
    }

    #[test]
    fn no_function_needs_no_mutable_borrow() {
        let lent = LentParameter::new(Vec::new(), Vec::new());
        assert_eq!(lent.mutable_borrow(), None);
    }
}
