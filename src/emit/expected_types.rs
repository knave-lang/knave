use super::function_casts::FunctionCasts;
use super::generic_callees::GenericCallees;
use super::open_instantiation::OpenInstantiation;
use super::open_instantiations::OpenInstantiations;
use super::open_literals::OpenLiterals;
use super::slice_coercions::SliceCoercions;
use super::type_context::TypeContext;
use crate::core::RustTemplate;
use crate::source::Span;
use crate::types::{PassedCall, Type, TypedDefinition, TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct ExpectedTypes<'a> {
    open_instantiations: OpenInstantiations,
    open_literals: OpenLiterals,
    slice_coercions: Option<SliceCoercions<'a>>,
    function_casts: Option<FunctionCasts<'a>>,
}

impl<'a> ExpectedTypes<'a> {
    pub(super) fn of<'c>(
        program: &'a TypedProgram,
        callees: &GenericCallees<'c>,
        definition: &'a TypedDefinition,
    ) -> Self
    where
        'c: 'a,
    {
        let item = &definition.value;
        Self {
            open_instantiations: OpenInstantiations::of(program, callees, item),
            open_literals: OpenLiterals::of(program, callees, item),
            slice_coercions: Some(SliceCoercions::of(program, callees.plan(), item)),
            function_casts: Some(FunctionCasts::of(program, callees.plan(), definition)),
        }
    }

    pub(super) fn literal_context(&self, literal: &TypedExpr, context: TypeContext) -> TypeContext {
        if self.open_literals.contains(literal) {
            TypeContext::Unknown
        } else {
            context
        }
    }

    pub(super) fn function_cast(&self, function: &TypedExpr) -> Option<Type> {
        self.function_casts.as_ref()?.type_of(function)
    }

    pub(super) fn skip_cast_search_in(&mut self, value: &TypedExpr, call: &PassedCall) {
        if let Some(casts) = &mut self.function_casts {
            casts.skip_cast_search_in(value, call);
        }
    }

    pub(super) fn resume_cast_search(&mut self) {
        if let Some(casts) = &mut self.function_casts {
            casts.resume_cast_search();
        }
    }

    pub(super) fn open_instantiation(&self, function: Span) -> Option<&OpenInstantiation> {
        self.open_instantiations.of_function(function)
    }

    pub(super) fn array_template(
        &self,
        template: &RustTemplate,
        call: Span,
    ) -> Option<RustTemplate> {
        self.slice_coercions.as_ref()?.template(template, call)
    }
}
