use crate::core::{ParsedTemplate, TemplateExpression};
use crate::ownership::result_source::ResultSource;
use crate::types::{PassedCall, Type, TypedExpr, TypedProgram};

pub struct OwnedClones<'p> {
    program: &'p TypedProgram,
}

impl<'p> OwnedClones<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn lent_by<'e>(&self, source: &ResultSource<'e>) -> Option<&'e TypedExpr> {
        let argument = source.argument();
        (source.wanted().take_the_reference() && self.include(argument)).then_some(argument)
    }

    fn include(&self, value: &TypedExpr) -> bool {
        Self::is_a_reference_to_a_named_type(&value.ty)
            && PassedCall::of(value).is_some_and(|call| self.clones_through_a_reference(call))
    }

    fn is_a_reference_to_a_named_type(ty: &Type) -> bool {
        matches!(ty, Type::Ref(_, cloned) if matches!(**cloned, Type::Named(..)))
    }

    fn clones_through_a_reference(&self, call: PassedCall) -> bool {
        let templates = &self.program.templates.borrows;
        matches!(call.arguments, [cloned]
            if Self::takes_one_reference_off(&call.callee.ty, &cloned.value.ty))
            && templates.read_template(call.callee, false, |template, _| {
                Self::is_a_method(template)
            })
    }

    fn takes_one_reference_off(function: &Type, cloned: &Type) -> bool {
        matches!(function, Type::Function(_, _, result)
            if cloned.reference_depth() == result.reference_depth() + 1)
    }

    fn is_a_method(template: &ParsedTemplate) -> bool {
        let operation = template.operation();
        matches!(operation.expression(), Ok(TemplateExpression::MethodCall(receiver, _))
            if receiver.placeholder().is_some())
    }
}
