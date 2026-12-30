use super::generic_function_local::GenericFunctionLocal;
use super::let_annotation::LetAnnotation;
use super::plan::EmitPlan;
use super::rust_template_local::RustTemplateLocal;
use super::type_context::TypeContext;
use crate::types::{TypedBinder, TypedExpr, TypedProgram};

pub(super) struct LetBinder<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
}

impl<'a> LetBinder<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self { program, plan }
    }

    pub(super) fn context(&self, binder: &TypedBinder, value: &TypedExpr) -> TypeContext {
        let annotation = LetAnnotation::new(self.program);
        match annotation.context(binder) {
            TypeContext::Known => TypeContext::Known,
            TypeContext::Unknown => annotation.context(&self.annotated(binder, value)),
        }
    }

    pub(super) fn annotated(&self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        let written = binder.with_written_type(value);
        let function = GenericFunctionLocal::new(self.plan).annotated(&written, value);
        RustTemplateLocal::new(self.program).annotated(function, value)
    }
}
