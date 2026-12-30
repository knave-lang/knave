use super::generic_callees::GenericCallees;
use super::open_instantiation::OpenInstantiation;
use super::open_instantiations::OpenInstantiations;
use super::open_literals::OpenLiterals;
use super::slice_coercions::SliceCoercions;
use super::type_context::TypeContext;
use super::untyped::{BareLiterals, LiteralSuffixes};
use crate::core::RustTemplate;
use crate::source::Span;
use crate::types::{TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct ExpectedTypes<'a> {
    open_instantiations: OpenInstantiations,
    literal_suffixes: LiteralSuffixes,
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
        let chosen = OpenLiterals::of(program, callees, item);
        let open_instantiations = OpenInstantiations::of(item, callees, &chosen.suffixes);
        let misread = if chosen.presume_a_type {
            let type_arguments = open_instantiations.written_type_arguments();
            BareLiterals::in_function(item, callees, (&chosen.suffixes, type_arguments))
                .that_rust_would_misread()
        } else {
            Vec::new()
        };
        Self {
            literal_suffixes: chosen.suffixes.with(misread),
            open_instantiations,
            slice_coercions: Some(SliceCoercions::of(program, callees.plan(), item)),
        }
    }

    pub(super) fn literal_context(&self, literal: &TypedExpr, context: TypeContext) -> TypeContext {
        if self.literal_suffixes.contain(literal) {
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
