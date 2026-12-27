use crate::core::{ParsedTemplate, RustTemplate, TemplateExpression};
use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::passed_borrow::PassedBorrow;
use crate::emit::path_step::PathStep;
use crate::ownership::SignatureShape;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda};

#[derive(Clone, Copy)]
pub struct ExpectedType<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> ExpectedType<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn misses_the_reference_of(self, path: &[&TypedExpr]) -> bool {
        (path.last()).is_some_and(|value| value.ty.is_reference() && self.sets_the_type_of(value))
            && Self::is_read_through(path)
    }

    fn is_read_through(path: &[&TypedExpr]) -> bool {
        (path.windows(2).rev())
            .take_while(|step| Self::passes_a_borrow_on(step[0]))
            .filter_map(|step| PathStep::first_of(step).passed_argument())
            .any(|(call, position)| PassedBorrow::of(&call.arguments[position]).is_read_through())
    }

    fn passes_a_borrow_on(form: &TypedExpr) -> bool {
        let is_a_plain_call = PassedCall::of(form)
            .is_some_and(|call| TypedLambda::inlinable_literal(call.callee).is_none());
        matches!(form.kind, TypedExprKind::Borrow(..)) || is_a_plain_call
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
        let parsed = ParsedTemplate::parse(&template.template)
            .expect("the expansion stage checked the template");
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
        let Some(signature) = self.rules.signatures().of(call.callee) else {
            return true;
        };
        let SignatureShape {
            parameters, result, ..
        } = signature.shape();
        receiver.any(&|part| {
            part.placeholder().is_some_and(|position| {
                let gives_its_type = self
                    .templates()
                    .of(&call.arguments[position].value)
                    .is_none();
                gives_its_type && parameters[position].contains(result)
            })
        })
    }

    fn templates(self) -> CalledTemplates<'p> {
        CalledTemplates::new(self.rules.program(), self.rules.plan())
    }
}
