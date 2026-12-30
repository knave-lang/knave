use rustc_hash::FxHashMap;

use crate::core::{BindingId, FieldLabel, FieldSpelling, ReferenceKind};
use crate::types::access::SchemeAccess;
use crate::types::expectation::SharedLayers;
use crate::types::forms::{DeclaredFieldReads, UnknownResolution};
use crate::types::owners::BuiltParts;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedArgument, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

pub(super) struct CopiedResult<'e, C> {
    context: C,
    lambda: &'e TypedLambda,
    bound: FxHashMap<BindingId, &'e TypedExpr>,
}

impl<'e, C: DeclaredFieldReads + SchemeAccess + UnknownResolution> CopiedResult<'e, C> {
    pub(super) fn new(context: C, lambda: &'e TypedLambda) -> Self {
        let bound = (lambda.body.let_bindings())
            .map(|(binder, value)| (binder.binding, value))
            .collect();
        Self {
            context,
            lambda,
            bound,
        }
    }

    pub(super) fn stored_reference(&self) -> Option<Type> {
        self.copied_by(self.lambda.body.tail()?)
    }

    fn copied_by(&self, value: &'e TypedExpr) -> Option<Type> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.copied_by(self.bound.get(binding)?)
            }
            TypedExprKind::Control(control) => self.copied_by_each(&control.results()),
            TypedExprKind::Borrow(ReferenceKind::Shared, lent) => self.held_by_a_local(lent),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => (self
                .part_built_into(owner, label))
            .and_then(|part| self.copied_by(part))
            .or_else(|| self.stored(owner, label)),
            _ => None,
        }
        .filter(|copied| SharedLayers::of(&self.context.resolve(&value.ty)).cover(copied))
    }

    fn held_by_a_local(&self, lent: &TypedExpr) -> Option<Type> {
        matches!(lent.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
            .then(|| self.context.resolve(&lent.ty))
            .filter(|held| matches!(held, Type::Ref(..)))
    }

    fn part_built_into(&self, owner: &'e TypedExpr, label: &FieldLabel) -> Option<&'e TypedExpr> {
        match &owner.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.part_built_into(self.bound.get(binding)?, label)
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => (fields.iter())
                .find_map(|(field, value)| (field.name == label.name).then_some(value)),
            TypedExprKind::Call(callee, arguments) => self.half_given_to(callee, arguments, label),
            _ => None,
        }
    }

    fn half_given_to(
        &self,
        callee: &TypedExpr,
        arguments: &'e [TypedArgument],
        label: &FieldLabel,
    ) -> Option<&'e TypedExpr> {
        let (TypedExprKind::Leaf(TypedLeaf::Global(function, _)), FieldSpelling::Pair(half)) =
            (&callee.kind, label.spelling)
        else {
            return None;
        };
        let scheme = self.context.schemes().schemes.scheme(*function)?;
        let argument = BuiltParts::argument_built_into(&scheme.body, half.index())?;
        Some(&arguments.get(argument)?.value)
    }

    fn copied_by_each(&self, results: &[&'e TypedExpr]) -> Option<Type> {
        let (first, others) = results.split_first()?;
        let copied = self.copied_by(first)?;
        (others.iter())
            .all(|other| self.copied_by(other).as_ref() == Some(&copied))
            .then_some(copied)
    }

    fn stored(&self, owner: &TypedExpr, label: &FieldLabel) -> Option<Type> {
        let owner = self.context.resolve(&owner.ty);
        let Type::Named(structure, arguments) = owner.referent() else {
            return None;
        };
        let read = (self.context).declared_read(*structure, &label.name, arguments)?;
        Some(self.context.resolve(&read.read)).filter(|stored| matches!(stored, Type::Ref(..)))
    }
}
