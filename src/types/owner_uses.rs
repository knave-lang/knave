use super::fields::FieldReader;
use super::passing::PassedCall;
use super::ty::Type;
use super::typed::{
    Borrow, TypedArgument, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};
use crate::core::BindingId;

pub(super) struct OwnerUses<'r> {
    reader: &'r FieldReader,
}

impl<'r> OwnerUses<'r> {
    pub(super) fn new(reader: &'r FieldReader) -> Self {
        Self { reader }
    }

    pub(super) fn take_owner_by_value(&self, definition: &TypedDefinition) -> bool {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return false;
        };
        let owner = Type::Generic(self.reader.owner);
        let mut owners = (lambda.params.iter()).filter(|param| param.ty == owner);
        let body = lambda.body.items.iter().map(|item| item.expr());
        owners.any(|param| {
            body.clone()
                .any(|expr| Self::uses_by_value(expr, param.binding))
        })
    }

    fn uses_by_value(expr: &TypedExpr, owner: BindingId) -> bool {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => *binding == owner,
            TypedExprKind::Struct(TypedStructExpr::Field(value, _))
            | TypedExprKind::Borrow(_, value)
                if Self::is_owner(value, owner) =>
            {
                false
            }
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                Self::uses_by_value(callee, owner)
                    || (arguments.iter()).any(|argument| Self::passes_by_value(argument, owner))
            }
            _ => (expr.children().into_iter()).any(|child| Self::uses_by_value(child, owner)),
        }
    }

    fn passes_by_value(argument: &TypedArgument, owner: BindingId) -> bool {
        let lent = matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
            && Self::is_owner(&argument.value, owner);
        !lent && Self::uses_by_value(&argument.value, owner)
    }

    fn is_owner(value: &TypedExpr, owner: BindingId) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(local)) if local == owner)
    }
}

#[cfg(test)]
mod tests {
    use super::OwnerUses;
    use crate::types::typed::TypedExprKind;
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
            let TypedExprKind::Fn(lambda) = &self.typed.definition_value(function).kind else {
                panic!("`{function}` is a function");
            };
            let returned = lambda.body.tail().expect("the function returns a value");
            OwnerUses::uses_by_value(returned, lambda.params[0].binding)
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
