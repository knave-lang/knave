use crate::core::BindingId;
use crate::source::Span;
use crate::types::fields::FieldReader;
use crate::types::passing::{ArgumentUsage, PassedCall, ReadUsage};
use crate::types::templates::TemplateBorrows;
use crate::types::traits::CopyRules;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedArgument, TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch,
    TypedStructExpr,
};

pub(in crate::types) struct OwnerUses<'t> {
    arguments: ArgumentUsage<'t>,
    copy: &'t CopyRules<'t>,
}

impl<'t> OwnerUses<'t> {
    pub(in crate::types) fn new(templates: &'t TemplateBorrows, copy: &'t CopyRules<'t>) -> Self {
        Self {
            arguments: ArgumentUsage::new(templates),
            copy,
        }
    }

    pub(in crate::types) fn first_move(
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
            | TypedExprKind::Borrow(_, value) => self.move_in_use(value, ReadUsage::Borrow, owner),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.move_in_match(matched, owner)
            }
            TypedExprKind::Recur(arguments) => self.move_in_recur(arguments, owner),
            _ if let Some(call) = PassedCall::of(expr) => self.move_in_call(call, owner),
            _ => self.move_in_any(expr.children(), owner),
        }
    }

    fn move_in_match(&self, matched: &TypedMatch, owner: BindingId) -> Option<Span> {
        let usage = ReadUsage::of_scrutinee(matched, self.copy);
        let bodies = (matched.arms.iter()).flat_map(|arm| arm.body.expressions());
        self.move_in_use(&matched.value, usage, owner)
            .or_else(|| self.move_in_any(bodies, owner))
    }

    fn move_in_recur(&self, arguments: &[TypedArgument], owner: BindingId) -> Option<Span> {
        arguments.iter().find_map(|argument| {
            self.move_in_use(&argument.value, ReadUsage::of_argument(argument), owner)
        })
    }

    fn move_in_call(&self, call: PassedCall<'_>, owner: BindingId) -> Option<Span> {
        let mut arguments = call.arguments.iter().enumerate();
        self.move_within(call.callee, owner).or_else(|| {
            arguments.find_map(|(position, argument)| {
                let usage = self.arguments.of(call.callee, position, argument);
                self.move_in_use(&argument.value, usage, owner)
            })
        })
    }

    fn move_in_any<'e>(
        &self,
        exprs: impl IntoIterator<Item = &'e TypedExpr>,
        owner: BindingId,
    ) -> Option<Span> {
        (exprs.into_iter()).find_map(|expr| self.move_within(expr, owner))
    }

    fn move_in_use(&self, value: &TypedExpr, usage: ReadUsage, owner: BindingId) -> Option<Span> {
        let lent = usage == ReadUsage::Borrow && Self::is_owner(value, owner);
        if lent {
            None
        } else {
            self.move_within(value, owner)
        }
    }

    fn is_owner(value: &TypedExpr, owner: BindingId) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(local)) if local == owner)
    }
}

#[cfg(test)]
mod tests {
    use super::OwnerUses;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::CopyRules;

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
            (type matched-by-block (fn (label) i64))
            (defn matched-by-block (tag) (match (do tag) (_ 1)))
            (type matched-without-binder (fn (label) i64))
            (defn matched-without-binder (tag) (match tag (_ 1)))
            (type matched-by-binder (fn (label) i64))
            (defn matched-by-binder (tag) (match tag (bound 1)))
            (type kept-in-arm (fn (label) label))
            (defn kept-in-arm (tag) (match tag (_ (keep tag))))
            (type lent-to-next-pass (fn (label label) i64))
            (defn lent-to-next-pass (tag spare)
              (loop (pass 0 (shown (ref _)) (ref spare))
                (if (< pass 1) (recur (+ pass 1) tag) pass)))
            (type given-to-next-pass (fn (label label) i64))
            (defn given-to-next-pass (tag spare)
              (loop (pass 0 shown spare)
                (if (< pass 1) (recur (+ pass 1) tag) pass)))
            (defn main ())";

        fn new() -> Self {
            Self {
                typed: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn takes_first_parameter_by_value(&self, function: &str) -> bool {
            let lambda = self.typed.lambda(function);
            let returned = lambda.body.tail().expect("the function returns a value");
            let program = self.typed.program();
            let copy = CopyRules::new(&program.declarations, &program.generics);
            OwnerUses::new(&program.templates.borrows, &copy)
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

    #[test]
    fn an_owner_matched_without_a_binder_is_not_used_by_value() {
        assert!(!UseFixture::new().takes_first_parameter_by_value("matched-without-binder"));
    }

    #[test]
    fn an_owner_matched_by_a_binder_is_used_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("matched-by-binder"));
    }

    #[test]
    fn an_owner_that_a_matched_block_returns_is_used_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("matched-by-block"));
    }

    #[test]
    fn an_owner_moved_in_the_arm_of_its_own_match_is_used_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("kept-in-arm"));
    }

    #[test]
    fn an_owner_lent_to_the_next_pass_is_not_used_by_value() {
        assert!(!UseFixture::new().takes_first_parameter_by_value("lent-to-next-pass"));
    }

    #[test]
    fn an_owner_given_to_the_next_pass_is_used_by_value() {
        assert!(UseFixture::new().takes_first_parameter_by_value("given-to-next-pass"));
    }
}
