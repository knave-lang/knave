use crate::ownership::undecided_copies::UndecidedCopies;
use crate::types::{CopyRules, Type, TypeDeclarations};

pub struct UnreportedMoves<'a> {
    copy: &'a CopyRules<'a>,
    undecided: UndecidedCopies<'a>,
}

impl<'a> UnreportedMoves<'a> {
    pub fn new(copy: &'a CopyRules<'a>, types: &'a TypeDeclarations) -> Self {
        Self {
            copy,
            undecided: UndecidedCopies::new(copy, types),
        }
    }

    pub fn include(&self, taken: &Type) -> bool {
        Self::may_be_a_mutable_reference(taken) || self.may_copy_only_in_rust(taken)
    }

    fn may_be_a_mutable_reference(taken: &Type) -> bool {
        matches!(taken.innermost_referent(), Type::Mut(..))
    }

    fn may_copy_only_in_rust(&self, taken: &Type) -> bool {
        let may_copy = (self.copy.path_rules())
            .hold_when(taken, |part| self.undecided.include(part).then_some(true));
        may_copy && !self.copy.is_copy(taken)
    }
}
