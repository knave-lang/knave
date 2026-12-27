use crate::core::{ParsedTemplate, RustTemplate, TemplateExpression};
use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::path_step::PathStep;
use crate::types::{Borrow, PassedCall, TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct ExpectedType<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> ExpectedType<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn conflicts_with(self, path: &[&TypedExpr]) -> bool {
        (path.last()).is_some_and(|value| value.ty.is_reference() && self.sets_the_type_of(value))
            && self.is_read_through(path)
    }

    fn is_read_through(self, path: &[&TypedExpr]) -> bool {
        let [.., form, item] = path else {
            return false;
        };
        let outside = &path[..path.len() - 1];
        if Self::is_a_borrow(form) {
            return !Self::is_a_borrow(item) && self.is_read_through(outside);
        }
        (PathStep::first_of(&[form, item]).passed_argument())
            .is_some_and(|(call, position)| self.is_read_by(call, position, outside))
    }

    fn is_a_borrow(form: &TypedExpr) -> bool {
        matches!(form.kind, TypedExprKind::Borrow(..))
    }

    fn is_read_by(self, call: PassedCall<'_>, position: usize, outside: &[&TypedExpr]) -> bool {
        let argument = &call.arguments[position];
        let collapsed_layers = argument.layers_collapsed_onto_a_shared_reference();
        self.hands_on_one_borrow(call, position)
            && self.hands_a_type_to_its_arguments(call)
            && (collapsed_layers.is_some_and(|layers| layers > 0)
                || self.takes_its_type_from_the_result(call, position)
                    && self.is_read_through(outside))
    }

    fn hands_on_one_borrow(self, call: PassedCall<'_>, position: usize) -> bool {
        let argument = &call.arguments[position];
        let borrows_again = matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
            || self.is_borrowed_by_the_text(call, position);
        let is_borrowed_twice = borrows_again && Self::is_a_borrow(&argument.value);
        !is_borrowed_twice && !matches!(argument.borrow, Borrow::Deref(_))
    }

    fn is_borrowed_by_the_text(self, call: PassedCall<'_>, position: usize) -> bool {
        let borrows_the_argument = |part: &TemplateExpression| match part {
            TemplateExpression::Reference { value, .. } => value.placeholder() == Some(position),
            _ => false,
        };
        self.templates().of(call.callee).is_some_and(|template| {
            let parsed = Self::parsed(&template);
            let operation = parsed.operation();
            (operation.expression()).is_ok_and(|text| text.any(&borrows_the_argument))
        })
    }

    fn hands_a_type_to_its_arguments(self, call: PassedCall<'_>) -> bool {
        match self.templates().of(call.callee) {
            Some(template) => self.sets_the_result_of_a_template(&template, call),
            None => true,
        }
    }

    fn takes_its_type_from_the_result(self, call: PassedCall<'_>, position: usize) -> bool {
        (self.rules.signatures().of(call.callee))
            .is_some_and(|signature| signature.shape().shares_a_generic_with_the_result(position))
    }

    fn sets_the_type_of(self, value: &TypedExpr) -> bool {
        PathStep::first_of(&[value, value]).starts_a_statement()
            || PassedCall::of(value).is_some_and(|call| self.sets_the_result_of(call))
    }

    fn sets_the_result_of(self, call: PassedCall<'_>) -> bool {
        let returns_a_generic = (self.rules.signatures().of(call.callee))
            .is_some_and(|signature| signature.shape().returns_a_generic());
        match self.templates().of(call.callee) {
            Some(template) => self.sets_the_result_of_a_template(&template, call),
            None => returns_a_generic,
        }
    }

    fn sets_the_result_of_a_template(self, template: &RustTemplate, call: PassedCall<'_>) -> bool {
        let parsed = Self::parsed(template);
        let operation = parsed.operation();
        match operation.expression().map(TemplateExpression::unwrapped) {
            Ok(TemplateExpression::MethodCall(receiver, arguments)) => {
                !arguments.is_empty() && !self.fixes_the_result(receiver, call)
            }
            Ok(expression) => matches!(
                expression,
                TemplateExpression::Call(..)
                    | TemplateExpression::Block(_)
                    | TemplateExpression::If(..)
                    | TemplateExpression::Match(..)
            ),
            Err(_) => true,
        }
    }

    fn fixes_the_result(self, receiver: &TemplateExpression, call: PassedCall<'_>) -> bool {
        (self.rules.signatures().of(call.callee)).is_some_and(|signature| {
            receiver.any(&|part| {
                (part.placeholder()).is_some_and(|position| {
                    self.gives_its_type(&call.arguments[position].value)
                        && signature.shape().names_the_result_in(position)
                })
            })
        })
    }

    fn gives_its_type(self, receiver: &TypedExpr) -> bool {
        self.templates().of(receiver).is_none()
    }

    fn parsed(template: &RustTemplate) -> ParsedTemplate {
        ParsedTemplate::parse(&template.template).expect("the expansion stage checked the template")
    }

    fn templates(self) -> CalledTemplates<'p> {
        CalledTemplates::new(self.rules.program(), self.rules.plan())
    }
}
