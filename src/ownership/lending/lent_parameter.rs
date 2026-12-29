use rustc_hash::FxHashSet;

use super::parameter_place::ParameterPlace;
use super::taken_mode::TakenMode;
use crate::core::{BindingId, ReferenceKind};

pub struct LentParameter {
    modes: Vec<TakenMode>,
    pub lenders: Vec<Lender>,
    pub taking_functions: FxHashSet<BindingId>,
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
    pub fn new(
        modes: Vec<TakenMode>,
        lenders: Vec<Lender>,
        taking_functions: FxHashSet<BindingId>,
    ) -> Self {
        Self {
            modes,
            lenders,
            taking_functions,
        }
    }

    pub fn borrow(&self) -> Option<ReferenceKind> {
        if !self.modes.is_empty() && self.modes.iter().all(|mode| mode.only_reads()) {
            Some(ReferenceKind::Shared)
        } else {
            self.mutable_borrow()
        }
    }

    pub fn mutable_borrow(&self) -> Option<ReferenceKind> {
        (!self.modes.is_empty() && self.modes.iter().all(|mode| mode.takes_a_mutable_borrow()))
            .then_some(ReferenceKind::Mutable)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::{LentParameter, TakenMode};
    use crate::core::ReferenceKind;
    use crate::ownership::functions::ParamMode;

    struct LentFixture;

    impl LentFixture {
        fn given(modes: &[ParamMode]) -> LentParameter {
            Self::taken(modes.iter().copied().map(TakenMode::AsLent).collect())
        }

        fn taken(modes: Vec<TakenMode>) -> LentParameter {
            LentParameter::new(modes, Vec::new(), FxHashSet::default())
        }
    }

    #[test]
    fn functions_that_only_read_share_one_borrow() {
        let borrow = LentFixture::given(&[ParamMode::Copy, ParamMode::Ref]).borrow();
        assert_eq!(borrow, Some(ReferenceKind::Shared));
    }

    #[test]
    fn a_function_that_changes_its_argument_needs_a_mutable_borrow() {
        let borrow = LentFixture::given(&[ParamMode::Ref, ParamMode::Mut]).borrow();
        assert_eq!(borrow, Some(ReferenceKind::Mutable));
    }

    #[test]
    fn a_copied_and_a_changed_argument_share_no_borrow() {
        let borrow = LentFixture::given(&[ParamMode::Copy, ParamMode::Mut]).borrow();
        assert_eq!(borrow, None);
    }

    #[test]
    fn a_function_that_owns_its_argument_takes_no_borrow() {
        let borrow = LentFixture::given(&[ParamMode::Ref, ParamMode::Own]).borrow();
        assert_eq!(borrow, None);
    }

    #[test]
    fn no_function_needs_no_borrow() {
        assert_eq!(LentFixture::given(&[]).borrow(), None);
    }

    #[test]
    fn functions_that_only_read_can_share_a_mutable_borrow() {
        let lent = LentFixture::given(&[ParamMode::Ref]);
        assert_eq!(lent.mutable_borrow(), Some(ReferenceKind::Mutable));
    }

    #[test]
    fn a_function_that_copies_its_argument_takes_no_mutable_borrow() {
        let lent = LentFixture::given(&[ParamMode::Ref, ParamMode::Copy]);
        assert_eq!(lent.mutable_borrow(), None);
    }

    #[test]
    fn no_function_needs_no_mutable_borrow() {
        let lent = LentFixture::given(&[]);
        assert_eq!(lent.mutable_borrow(), None);
    }

    #[test]
    fn a_function_typed_by_value_shares_only_a_shared_borrow() {
        let lent = LentFixture::taken(vec![TakenMode::TypedByValue(ParamMode::Ref)]);
        assert_eq!(lent.borrow(), Some(ReferenceKind::Shared));
        assert_eq!(lent.mutable_borrow(), None);
    }
}
