use super::generic_callees::GenericCallees;
use super::open_instantiations::OpenInstantiations;
use super::open_literals::OpenLiterals;
use super::slice_coercions::SliceCoercions;
use super::type_context::TypeContext;
use crate::core::RustTemplate;
use crate::source::Span;
use crate::types::{TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct ExpectedTypes<'a> {
    open_instantiations: OpenInstantiations,
    open_literals: OpenLiterals,
    slice_coercions: Option<SliceCoercions<'a>>,
}

impl<'a> ExpectedTypes<'a> {
    pub(super) fn of<'c>(
        program: &'a TypedProgram,
        callees: &GenericCallees<'c>,
        item: &'a TypedExpr,
    ) -> Self
    where
        'c: 'a,
    {
        let open_literals = OpenLiterals::of(program, callees, item);
        Self {
            open_instantiations: OpenInstantiations::of(callees, &open_literals, item),
            open_literals,
            slice_coercions: Some(SliceCoercions::of(program, callees.plan(), item)),
        }
    }

    pub(super) fn literal_context(&self, literal: &TypedExpr, context: TypeContext) -> TypeContext {
        if self.open_literals.contains(literal) {
            TypeContext::Unknown
        } else {
            context
        }
    }

    pub(super) fn leaves_instantiation_open(&self, function: Span) -> bool {
        self.open_instantiations.contains(function)
    }

    pub(super) fn array_template(
        &self,
        template: &RustTemplate,
        call: Span,
    ) -> Option<RustTemplate> {
        self.slice_coercions.as_ref()?.template(template, call)
    }
}
