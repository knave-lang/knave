use super::function_casts::{FunctionCast, FunctionCasts};
use super::generic_callees::GenericCallees;
use super::open_instantiation::OpenInstantiation;
use super::open_instantiations::OpenInstantiations;
use super::open_literals::OpenLiterals;
use super::slice_coercions::SliceCoercions;
use super::struct_functions::StructFunctions;
use super::type_context::TypeContext;
use super::type_position::TypePosition;
use crate::core::RustTemplate;
use crate::source::Span;
use crate::types::{PassedCall, TypedDefinition, TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct ExpectedTypes<'a> {
    open_instantiations: OpenInstantiations,
    open_literals: OpenLiterals,
    slice_coercions: Option<SliceCoercions<'a>>,
    function_casts: Option<FunctionCasts<'a>>,
}

impl<'a> ExpectedTypes<'a> {
    pub(super) fn of<'c>(
        (program, callees): (&'a TypedProgram, &GenericCallees<'c>),
        (definition, result_position): (&'a TypedDefinition, TypePosition),
        struct_functions: StructFunctions,
    ) -> Self
    where
        'c: 'a,
    {
        let item = &definition.value;
        let casts = FunctionCasts::of(
            (program, callees.plan()),
            (definition, result_position),
            struct_functions,
        );
        Self {
            open_instantiations: OpenInstantiations::of(program, callees, item),
            open_literals: OpenLiterals::of(program, callees, item),
            slice_coercions: Some(SliceCoercions::of(program, callees.plan(), item)),
            function_casts: Some(casts),
        }
    }

    pub(super) fn literal_context(&self, literal: &TypedExpr, context: TypeContext) -> TypeContext {
        if self.open_literals.contains(literal) {
            TypeContext::Unknown
        } else {
            context
        }
    }

    pub(super) fn function_cast(&self, function: &TypedExpr) -> Option<FunctionCast> {
        self.function_casts.as_ref()?.of_function(function)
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
