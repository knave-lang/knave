use crate::core::{ParsedTemplate, TemplateExpression};
use crate::ownership::result_source::ResultSource;
use crate::types::owners::LendingExpression;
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
        self.is_a_reference_to_a_rust_value(&value.ty)
            && PassedCall::of(value).is_some_and(|call| self.clones_a_folded_borrow(call))
    }

    fn is_a_reference_to_a_rust_value(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!(ty, Type::Ref(_, cloned)
            if matches!(**cloned, Type::Named(binding, _) if rust_types.get(binding).is_some()))
    }

    fn clones_a_folded_borrow(&self, call: PassedCall) -> bool {
        let templates = &self.program.templates.borrows;
        matches!(call.arguments, [cloned]
            if LendingExpression::new(&cloned.value).borrows_a_borrow()
                && Self::gives_what_it_borrows(&call.callee.ty, &cloned.value.ty))
            && templates.read_template(call.callee, false, |template, _| {
                Self::is_a_method(template)
            })
    }

    fn gives_what_it_borrows(function: &Type, cloned: &Type) -> bool {
        matches!(function, Type::Function(_, _, result)
            if cloned.reference_depth() == result.reference_depth() + 1
                && cloned.innermost_referent() == result.innermost_referent())
    }

    fn is_a_method(template: &ParsedTemplate) -> bool {
        let operation = template.operation();
        matches!(operation.expression(), Ok(TemplateExpression::MethodCall(receiver, _))
            if receiver.placeholder().is_some())
    }
}
