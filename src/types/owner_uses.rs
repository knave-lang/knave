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

#[cfg(test)]
mod tests {
    use super::OwnerUses;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct UseFixture {
        typed: TypedProgramFixture,
    }

    impl UseFixture {
        const SOURCE: &str = "
            (defstruct label :text string)
            (type keep (fn (label) label))
            (defn keep (tag) tag)
            (type other (fn (label label) label))
            (defn other (tag spare) spare)
            (type passed (fn (label) label))
            (defn passed (tag) (keep tag))
            (type field-of-kept (fn (label) i64))
            (defn field-of-kept (tag) (len (:text (keep tag))))
            (defn main ())";

        fn new() -> Self {
            Self {
                typed: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn takes_first_parameter_by_value(&self, function: &str) -> bool {
            let lambda = self.typed.lambda(function);
            let returned = lambda.body.tail().expect("the function returns a value");
            OwnerUses::move_within(returned, lambda.params[0].binding).is_some()
        }
    }

    #[test]
    fn a_returned_owner_is_used_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("keep"));
    }

    #[test]
    fn another_returned_parameter_leaves_the_owner_unused() {
        assert!(!UseFixture::new().takes_first_parameter_by_value("other"));
    }

    #[test]
    fn an_owner_passed_by_value_is_used_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("passed"));
    }

    #[test]
    fn a_field_of_a_call_that_takes_the_owner_uses_it_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("field-of-kept"));
    }
}
