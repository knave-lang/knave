use crate::core::BindingId;
use crate::emit::let_binder::LetBinder;
use crate::emit::plan::EmitPlan;
use crate::emit::type_context::TypeContext;
use crate::types::stated_types::{
    LocalSource, LocalSources, SoughtNumber, StatedTypes, StatingRules,
};
use crate::types::{
    ClosureAnnotations, Type, TypedBinder, TypedDefinition, TypedExpr, TypedLambda, TypedProgram,
};

pub(super) struct UntypedValues<'a> {
    stated: StatedTypes<RustTypeRules<'a>>,
}

impl<'a> UntypedValues<'a> {
    pub(super) fn in_function(
        function: &'a TypedExpr,
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
    ) -> Self {
        Self {
            stated: StatedTypes::new(RustTypeRules {
                program,
                plan,
                sources: LocalSources::in_function(function),
            }),
        }
    }

    pub(super) fn include(&self, value: &TypedExpr, sought: SoughtNumber<'_>) -> bool {
        !self.stated.include(value, sought)
    }
}

struct RustTypeRules<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    sources: LocalSources<'a>,
}

impl StatingRules for RustTypeRules<'_> {
    fn program(&self) -> &TypedProgram {
        self.program
    }

    fn definition(&self, binding: BindingId) -> Option<&TypedDefinition> {
        self.plan.definition(binding)
    }

    fn number_literals_state_their_type(&self) -> bool {
        true
    }

    fn let_states_its_type(&self, binder: &TypedBinder, value: &TypedExpr) -> bool {
        let binders = LetBinder::new(self.program, self.plan);
        matches!(binders.context(binder, value), TypeContext::Known)
    }

    fn stated_parameter_types<'l>(&self, closure: &'l TypedLambda) -> Vec<Option<&'l Type>> {
        ClosureAnnotations::new(self.program).written_parameter_types(closure)
    }

    fn untyped_source(&self, local: BindingId) -> Option<LocalSource<'_>> {
        self.sources.source(local, |binder, value| {
            self.let_states_its_type(binder, value)
        })
    }
}
