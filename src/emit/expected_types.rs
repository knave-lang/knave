use super::function_slots::SharedFunctions;
use super::generic_callees::GenericCallees;
use super::held_closures::HeldClosures;
use super::open_literals::OpenLiterals;
use super::slice_coercions::SliceCoercions;
use super::type_context::TypeContext;
use crate::core::RustTemplate;
use crate::source::Span;
use crate::types::{PassedCall, TypedBinder, TypedDefinition, TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct ExpectedTypes<'a> {
    open_literals: OpenLiterals,
    slice_coercions: Option<SliceCoercions<'a>>,
    shared_functions: SharedFunctions<'a>,
}

impl<'a> ExpectedTypes<'a> {
    pub(super) fn of<'c>(
        program: &'a TypedProgram,
        callees: &GenericCallees<'c>,
        item: &'a TypedDefinition,
    ) -> Self
    where
        'c: 'a,
    {
        Self {
            open_literals: OpenLiterals::of(program, callees, &item.value),
            slice_coercions: Some(SliceCoercions::of(program, callees.plan(), &item.value)),
            shared_functions: SharedFunctions::of(program, callees.plan(), item),
        }
    }

    pub(super) fn literal_context(&self, literal: &TypedExpr, context: TypeContext) -> TypeContext {
        if self.open_literals.contains(literal) {
            TypeContext::Unknown
        } else {
            context
        }
    }

    pub(super) fn annotated(&self, binder: TypedBinder) -> TypedBinder {
        self.shared_functions.annotated(binder)
    }

    pub(super) fn pointers_in(&self, binder: &TypedBinder) -> HeldClosures {
        self.shared_functions.pointers_in(binder)
    }

    pub(super) fn pass(&mut self, call: &PassedCall) {
        self.shared_functions.pass(call);
    }

    pub(super) fn needs_type(&self, value: &TypedExpr) -> bool {
        self.shared_functions.needs_type(value)
    }

    pub(super) fn array_template(
        &self,
        template: &RustTemplate,
        call: Span,
    ) -> Option<RustTemplate> {
        self.slice_coercions.as_ref()?.template(template, call)
    }
}
