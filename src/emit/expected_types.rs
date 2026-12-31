use super::expressions::coerced_exits::CoercedExits;
use super::generic_callees::GenericCallees;
use super::open_instantiation::OpenInstantiation;
use super::open_instantiations::OpenInstantiations;
use super::open_literals::OpenLiterals;
use super::slice_coercions::SliceCoercions;
use super::struct_functions::StructFunctions;
use super::type_context::TypeContext;
use crate::core::RustTemplate;
use crate::source::Span;
use crate::types::{TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct ExpectedTypes<'a> {
    coerced_exits: CoercedExits,
    open_instantiations: OpenInstantiations,
    open_literals: OpenLiterals,
    slice_coercions: Option<SliceCoercions<'a>>,
    struct_functions: StructFunctions,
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
        Self {
            coerced_exits: CoercedExits::of(item),
            open_instantiations: OpenInstantiations::of(program, callees, item),
            open_literals: OpenLiterals::of(program, callees, item),
            slice_coercions: Some(SliceCoercions::of(program, callees.plan(), item)),
            struct_functions: StructFunctions::default(),
        }
    }

    pub(super) fn with_struct_functions(self, struct_functions: StructFunctions) -> Self {
        Self {
            struct_functions,
            ..self
        }
    }

    pub(super) fn need_function_type_at(&self, value: &TypedExpr) -> bool {
        self.struct_functions.need_type_at(value)
    }

    pub(super) fn without_coercion<'e>(&self, value: &'e TypedExpr) -> &'e TypedExpr {
        self.coerced_exits.without_coercion(value)
    }

    pub(super) fn literal_context(&self, literal: &TypedExpr, context: TypeContext) -> TypeContext {
        if self.open_literals.contains(literal) {
            TypeContext::Unknown
        } else {
            context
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
