use super::field_reader::FieldReader;
use crate::core::{BindingId, ReferenceKind};
use crate::types::changed_root::ChangedRoot;
use crate::types::passing::PassedCall;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedStructExpr};
use crate::types::unborrowed::Unborrowed;

pub(in crate::types) struct FieldChanges<'r> {
    reader: &'r FieldReader,
}

impl<'r> FieldChanges<'r> {
    pub(in crate::types) fn new(reader: &'r FieldReader) -> Self {
        Self { reader }
    }

    pub(in crate::types) fn changed_roots(&self, expr: &TypedExpr) -> Vec<BindingId> {
        let changed = self.places(expr).into_iter();
        changed.filter_map(TypedExpr::place_root).collect()
    }

    pub(in crate::types) fn places<'e>(&self, expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        let within = expr.children().into_iter();
        (self.places_changed_by(expr).into_iter())
            .filter(|place| self.reads_owner(place))
            .chain(within.flat_map(|child| self.places(child)))
            .collect()
    }

    pub(in crate::types) fn change_a_shared_owner(&self, expr: &TypedExpr) -> bool {
        let is_shared = |place: &TypedExpr| {
            (place.field_place()).is_some_and(|place| matches!(place.root_type, Type::Ref(..)))
        };
        self.places(expr).into_iter().any(is_shared)
    }

    fn places_changed_by<'e>(&self, expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => vec![place],
            _ => (PassedCall::of(expr).into_iter())
                .flat_map(Self::changed_arguments)
                .map(|(_, place)| place)
                .collect(),
        }
    }

    pub(super) fn changed_arguments(call: PassedCall<'_>) -> Vec<(usize, &TypedExpr)> {
        let PassedCall { callee, arguments } = call;
        let parameters = callee.ty.parameters().unwrap_or_default();
        let changes = |position: usize, argument: &TypedArgument| {
            argument.borrow == Borrow::Mutable
                || matches!(parameters.get(position), Some(Type::Mut(..)))
        };
        let place = |value| ChangedRoot::written_loan(value).unwrap_or(value);
        (arguments.iter().enumerate())
            .filter(|(position, argument)| changes(*position, argument))
            .map(|(position, argument)| (position, place(&argument.value)))
            .collect()
    }

    pub(in crate::types) fn reads_owner(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(value, label)) => {
                let is_owner = Unborrowed::of(&value.ty) == &Type::Generic(self.reader.owner);
                is_owner && label.name == self.reader.field || self.reads_owner(value)
            }
            _ => false,
        }
    }
}
