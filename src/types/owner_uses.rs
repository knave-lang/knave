use super::fields::FieldReader;
use super::passing::PassedCall;
use super::ty::Type;
use super::typed::{
    Borrow, TypedArgument, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};
use crate::core::BindingId;
use crate::source::Span;

pub(super) struct OwnerUses<'r> {
    reader: &'r FieldReader,
}

impl<'r> OwnerUses<'r> {
    pub(super) fn new(reader: &'r FieldReader) -> Self {
        Self { reader }
    }

    pub(super) fn first_move(&self, definition: &TypedDefinition) -> Option<Span> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let owner = Type::Generic(self.reader.owner);
        let mut owners = (lambda.params.iter()).filter(|param| param.ty == owner);
        let body = lambda.body.items.iter().map(|item| item.expr());
        owners.find_map(|param| {
            body.clone()
                .find_map(|expr| Self::move_within(expr, param.binding))
        })
    }

    fn move_within(expr: &TypedExpr, owner: BindingId) -> Option<Span> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                (*binding == owner).then_some(expr.span)
            }
            TypedExprKind::Struct(TypedStructExpr::Field(value, _))
            | TypedExprKind::Borrow(_, value)
                if Self::is_owner(value, owner) =>
            {
                None
            }
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                let passed =
                    || (arguments.iter()).find_map(|argument| Self::passed_move(argument, owner));
                Self::move_within(callee, owner).or_else(passed)
            }
            _ => (expr.children().into_iter()).find_map(|child| Self::move_within(child, owner)),
        }
    }

    fn passed_move(argument: &TypedArgument, owner: BindingId) -> Option<Span> {
        let lent = matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
            && Self::is_owner(&argument.value, owner);
        if lent {
            None
        } else {
            Self::move_within(&argument.value, owner)
        }
    }

    fn is_owner(value: &TypedExpr, owner: BindingId) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(local)) if local == owner)
    }
}
