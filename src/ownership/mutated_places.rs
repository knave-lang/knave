use crate::core::{BindingId, ReferenceKind};
use crate::types::{
    ChangedRoot, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub struct MutatedPlaces;

impl MutatedPlaces {
    pub fn roots_in(expr: &TypedExpr) -> Vec<BindingId> {
        match (&expr.kind, PassedCall::of(expr)) {
            (TypedExprKind::Borrow(ReferenceKind::Mutable, place), _) => Self::roots_of(place),
            (_, Some(call)) => Self::passed_mutably(&call)
                .flat_map(|argument| Self::roots_of(&argument.value))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn passed_mutably<'e>(call: &PassedCall<'e>) -> impl Iterator<Item = &'e TypedArgument> {
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        (call.arguments.iter().enumerate())
            .filter(|(position, argument)| {
                ChangedRoot::takes_mutably(argument, parameters.get(*position))
            })
            .map(|(_, argument)| argument)
    }

    fn roots_of(place: &TypedExpr) -> Vec<BindingId> {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => vec![*local],
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
            | TypedExprKind::Borrow(_, owner)
            | TypedExprKind::Deref(owner) => Self::roots_of(owner),
            TypedExprKind::Control(control) => (control.results().into_iter())
                .flat_map(Self::roots_of)
                .collect(),
            _ => Vec::new(),
        }
    }
}
