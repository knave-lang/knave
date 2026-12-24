use crate::core::{ClosureKind, Expr, ExprKind};
use crate::types::generalization::MentionedGenerics;
use crate::types::ty::Type;
use crate::types::unifier::Unifier;

pub(super) struct UnwrittenTypes<'u> {
    unifier: &'u mut Unifier,
}

impl<'u> UnwrittenTypes<'u> {
    pub(super) fn new(unifier: &'u mut Unifier) -> Self {
        Self { unifier }
    }

    pub(super) fn of_pinned(&mut self, pinned: &Type) -> Type {
        let fresh = MentionedGenerics::of(pinned)
            .into_ids()
            .into_iter()
            .map(|generic| (generic, self.unifier.fresh()))
            .collect();
        pinned.substitute(&fresh)
    }

    pub(super) fn of_value(&mut self, value: &Expr) -> Type {
        let ExprKind::Fn(lambda) = value.kind() else {
            return self.unifier.fresh();
        };
        let parameters = lambda.params.iter().map(|_| self.unifier.fresh()).collect();
        Type::Function(ClosureKind::Fn, parameters, Box::new(self.unifier.fresh()))
    }
}
