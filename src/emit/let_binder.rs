use super::generic_function_local::GenericFunctionLocal;
use super::plan::EmitPlan;
use super::rust_template_local::RustTemplateLocal;
use crate::types::{TypedBinder, TypedExpr, TypedProgram};

pub(super) struct LetBinder<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
}

impl<'a> LetBinder<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self { program, plan }
    }

    pub(super) fn annotated(&self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        let written = binder.with_written_type(value);
        let function = GenericFunctionLocal::new(self.plan).annotated(&written, value);
        RustTemplateLocal::new(self.program).annotated(function, value)
    }
}
