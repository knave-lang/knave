use rustc_hash::FxHashSet;

use super::closure_tie::TiedLifetime;
use super::let_values::LetValues;
use crate::core::BindingId;
use crate::ownership::signatures::{
    MethodElisions, MethodSignature, SharedLifetimes, TraitMethodElisions,
};
use crate::types::{
    DefinitionTable, ParameterRole, RecordedClosures, ResultRegions, TypedDefinition, TypedExpr,
    TypedExprKind, TypedLambda, TypedProgram,
};

pub struct LastingParameters<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    elisions: TraitMethodElisions,
    of_closures: FxHashSet<BindingId>,
}

impl<'p> LastingParameters<'p> {
    pub fn new(
        program: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
        lets: &LetValues<'p>,
    ) -> Self {
        let borrowed = program.ownership.lambdas.borrowing.values().flatten();
        let returned = lets
            .unannotated()
            .flat_map(|value| Self::returned_by_closure(program, value));
        Self {
            program,
            definitions,
            elisions: TraitMethodElisions::new(program),
            of_closures: borrowed.copied().chain(returned).collect(),
        }
    }

    fn returned_by_closure(program: &TypedProgram, value: &TypedExpr) -> FxHashSet<BindingId> {
        match &value.kind {
            TypedExprKind::Fn(lambda) if RecordedClosures::new(program).includes(&value.ty) => {
                (program.ownership.regions).of(ParameterRole::FlowsToResult, lambda.as_ref())
            }
            _ => FxHashSet::default(),
        }
    }

    pub fn for_tie(
        &self,
        definition: &TypedDefinition,
        lifetime: TiedLifetime,
    ) -> FxHashSet<BindingId> {
        let shared = self.shared_by(definition);
        match lifetime {
            TiedLifetime::Enclosing => self.of_closures.union(&shared).copied().collect(),
            TiedLifetime::EveryCaller if shared.is_empty() => self.of_closures.clone(),
            TiedLifetime::EveryCaller => FxHashSet::default(),
        }
    }

    fn shared_by(&self, definition: &TypedDefinition) -> FxHashSet<BindingId> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return FxHashSet::default();
        };
        let methods = MethodElisions::new(self.program, self.definitions, &self.elisions);
        if methods.is_method(definition.binding) {
            self.shared_by_method(&methods, definition, lambda)
        } else {
            self.shared_by_function(definition, lambda)
        }
    }

    fn shared_by_method(
        &self,
        methods: &MethodElisions<'_, 'p>,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        let lifetimes = methods.lifetimes(definition.binding);
        let method = MethodSignature {
            definition,
            ty: &definition.value.ty,
            receiver: methods.receiver(definition.binding),
        };
        if SharedLifetimes::new(self.program).is_named_by_method(&method, &lifetimes) {
            methods.shared_parameters(lambda, &lifetimes)
        } else {
            FxHashSet::default()
        }
    }

    fn shared_by_function(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        if SharedLifetimes::new(self.program).is_named_by_function(definition, lambda) {
            ResultRegions::of(&self.program.ownership.regions, lambda).sharing()
        } else {
            FxHashSet::default()
        }
    }
}
