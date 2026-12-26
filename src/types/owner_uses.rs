use super::fields::FieldReader;
use super::passing::PassedCall;
use super::templates::TemplateBorrows;
use super::ty::Type;
use super::typed::{
    Borrow, TypedArgument, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};
use crate::core::BindingId;
use crate::source::Span;

pub(super) struct OwnerUses<'t> {
    templates: &'t TemplateBorrows,
}

impl<'t> OwnerUses<'t> {
    pub(super) fn new(templates: &'t TemplateBorrows) -> Self {
        Self { templates }
    }

    pub(super) fn first_move(
        &self,
        reader: &FieldReader,
        definition: &TypedDefinition,
    ) -> Option<Span> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let owner = Type::Generic(reader.owner);
        let mut owners = (lambda.params.iter()).filter(|param| param.ty == owner);
        let body = lambda.body.items.iter().map(|item| item.expr());
        owners.find_map(|param| {
            body.clone()
                .find_map(|expr| self.move_within(expr, param.binding))
        })
    }

    fn move_within(&self, expr: &TypedExpr, owner: BindingId) -> Option<Span> {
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
            _ if let Some(call) = PassedCall::of(expr) => self.move_in_call(call, owner),
            _ => (expr.children().into_iter()).find_map(|child| self.move_within(child, owner)),
        }
    }

    fn move_in_call(&self, call: PassedCall<'_>, owner: BindingId) -> Option<Span> {
        let mut arguments = call.arguments.iter().enumerate();
        self.move_within(call.callee, owner).or_else(|| {
            arguments.find_map(|(position, argument)| {
                let lent = Self::is_owner(&argument.value, owner)
                    && self.is_lent(call.callee, position, argument);
                if lent {
                    None
                } else {
                    self.move_within(&argument.value, owner)
                }
            })
        })
    }

    fn is_lent(&self, callee: &TypedExpr, position: usize, argument: &TypedArgument) -> bool {
        matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
            || self.templates.borrows(callee, position)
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
            (def keep-second (rust \"(std::mem::size_of_val(&{&0}), {1}).1\" (fn (label label) label)))
            (type lent-to-template (fn (label label) label))
            (defn lent-to-template (tag spare) (keep-second tag spare))
            (type given-to-template (fn (label label) label))
            (defn given-to-template (tag spare) (keep-second spare tag))
            (type kept-for-template (fn (label label) label))
            (defn kept-for-template (tag spare) (keep-second (keep tag) spare))
            (defn main ())";

        fn new() -> Self {
            Self {
                typed: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn takes_first_parameter_by_value(&self, function: &str) -> bool {
            let lambda = self.typed.lambda(function);
            let returned = lambda.body.tail().expect("the function returns a value");
            OwnerUses::new(&self.typed.program().template_borrows)
                .move_within(returned, lambda.params[0].binding)
                .is_some()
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

    #[test]
    fn an_owner_at_a_position_that_a_template_borrows_is_not_used_by_value() {
        assert!(!UseFixture::new().takes_first_parameter_by_value("lent-to-template"));
    }

    #[test]
    fn an_owner_at_a_position_that_a_template_takes_is_used_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("given-to-template"));
    }

    #[test]
    fn an_owner_moved_inside_a_borrowed_operand_is_used_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("kept-for-template"));
    }
}
