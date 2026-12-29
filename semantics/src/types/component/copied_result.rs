use rustc_hash::FxHashMap;

use crate::core::{BindingId, FieldLabel};
use crate::types::forms::{DeclaredFieldReads, UnknownResolution};
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr};

pub(super) struct CopiedResult<'e, C> {
    context: C,
    lambda: &'e TypedLambda,
    bound: FxHashMap<BindingId, &'e TypedExpr>,
}

impl<'e, C: DeclaredFieldReads + UnknownResolution> CopiedResult<'e, C> {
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

    fn copied_by(&self, value: &TypedExpr) -> Option<Type> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.copied_by(self.bound.get(binding)?)
            }
            TypedExprKind::Control(control) => self.copied_by_each(&control.results()),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                (self.stored(owner, label)).filter(|stored| self.is_typed_behind(value, stored))
            }
            _ => None,
        }
    }

    fn copied_by_each(&self, results: &[&TypedExpr]) -> Option<Type> {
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

    fn is_typed_behind(&self, read: &TypedExpr, stored: &Type) -> bool {
        matches!(self.context.resolve(&read.ty), Type::Ref(_, referent) if *referent == *stored)
    }
}
