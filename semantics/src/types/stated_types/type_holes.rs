use crate::source::Span;
use crate::types::ty::Type;
use crate::types::unifier::Unifier;

pub(super) struct TypeHoles {
    unifier: Unifier,
    span: Span,
}

impl TypeHoles {
    pub(super) fn new(span: Span) -> Self {
        Self {
            unifier: Unifier::default(),
            span,
        }
    }

    pub(super) fn hole(&mut self) -> Type {
        self.unifier.fresh()
    }

    pub(super) fn is_filled(&self, ty: &Type) -> bool {
        !self.unifier.resolve(ty).has_vars()
    }

    pub(super) fn beneath_borrows(&self, ty: &Type) -> Type {
        match self.unifier.shallow(ty) {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.beneath_borrows(&inner),
            other => other,
        }
    }

    pub(super) fn meet(&mut self, left: &Type, right: &Type) {
        let left = self.beneath_borrows(left);
        let right = self.beneath_borrows(right);
        match (&left, &right) {
            (Type::Var(_), _) | (_, Type::Var(_)) => self.fill(&left, &right),
            (Type::Named(..), Type::Named(..)) | (Type::Function(..), Type::Function(..)) => {
                self.meet_each(&left.parts(), &right.parts());
            }
            _ => {}
        }
    }

    fn fill(&mut self, left: &Type, right: &Type) {
        self.unifier.unify(left, right, self.span).ok();
    }

    fn meet_each(&mut self, left: &[&Type], right: &[&Type]) {
        for (left, right) in left.iter().zip(right) {
            self.meet(left, right);
        }
    }
}
