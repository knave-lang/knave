use super::fixed_type_arguments::FixedTypeArguments;
use super::literal_suffixes::LiteralSuffixes;
use crate::core::BindingId;
use crate::emit::bound_literal::BoundLiteral;
use crate::emit::let_binder::LetBinder;
use crate::emit::plan::EmitPlan;
use crate::emit::type_context::TypeContext;
use crate::types::stated_types::{LocalSource, LocalSources, StatingRules, UntypedSources};
use crate::types::{
    ClosureAnnotations, GenericId, Type, TypedBinder, TypedDefinition, TypedExpr, TypedLambda,
    TypedProgram,
};

pub(in crate::emit) struct RustTypeRules<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    suffixes: &'a LiteralSuffixes,
    type_arguments: FixedTypeArguments,
    sources: &'a dyn UntypedSources,
    closures_state_their_types: bool,
}

impl<'a> RustTypeRules<'a> {
    pub(in crate::emit) fn new(
        sources: &'a LocalSources<'_>,
        (program, plan): (&'a TypedProgram, &'a EmitPlan<'a>),
        suffixes: &'a LiteralSuffixes,
    ) -> Self {
        Self {
            program,
            plan,
            suffixes,
            type_arguments: FixedTypeArguments::default(),
            sources,
            closures_state_their_types: true,
        }
    }

    pub(in crate::emit) fn with_closures_left_open(self) -> Self {
        Self {
            closures_state_their_types: false,
            ..self
        }
    }

    pub(super) fn with_type_arguments(self, type_arguments: FixedTypeArguments) -> Self {
        Self {
            type_arguments,
            ..self
        }
    }
}

impl StatingRules for RustTypeRules<'_> {
    fn program(&self) -> &TypedProgram {
        self.program
    }

    fn definition(&self, binding: BindingId) -> Option<&TypedDefinition> {
        self.plan.definition(binding)
    }

    fn number_literal_states_its_type(&self, literal: &TypedExpr) -> bool {
        self.suffixes.state_the_type_of(literal)
    }

    fn literal_that_replaces<'e>(&self, block: &'e TypedExpr) -> Option<&'e TypedExpr> {
        BoundLiteral::of(block)
    }

    fn writes_type_argument(&self, function: &TypedExpr, parameter: GenericId) -> bool {
        self.type_arguments.include(function, parameter)
    }

    fn let_states_its_type(&self, binder: &TypedBinder, value: &TypedExpr) -> bool {
        let binders = LetBinder::new(self.program, self.plan);
        matches!(binders.context(binder, value), TypeContext::Known)
    }

    fn closures_state_their_types(&self) -> bool {
        self.closures_state_their_types
    }

    fn stated_parameter_types<'l>(&self, closure: &'l TypedLambda) -> Vec<Option<&'l Type>> {
        ClosureAnnotations::new(self.program).written_parameter_types(closure)
    }

    fn called_parameter_types<'l>(
        &self,
        callee: &TypedExpr,
        closure: &'l TypedLambda,
    ) -> Vec<Option<&'l Type>> {
        ClosureAnnotations::new(self.program).called_parameter_types(callee, closure)
    }

    fn untyped_source(&self, local: BindingId) -> Option<LocalSource<'_>> {
        self.sources.source(local, &|binder, value| {
            self.let_states_its_type(binder, value)
        })
    }
}
