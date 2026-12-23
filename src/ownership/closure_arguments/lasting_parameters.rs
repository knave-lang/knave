use rustc_hash::FxHashSet;

use super::closure_tie::TiedLifetime;
use super::let_values::LetValues;
use crate::core::BindingId;
use crate::ownership::signatures::SharedParameters;
use crate::types::{
    DefinitionTable, ParameterRole, RecordedClosures, TypedDefinition, TypedExpr, TypedExprKind,
    TypedProgram,
};

pub struct LastingParameters<'p> {
    shared: SharedParameters<'p>,
    of_closures: FxHashSet<BindingId>,
}

impl<'p> LastingParameters<'p> {
    pub fn new(
        program: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
        lets: &LetValues<'p>,
    ) -> Self {
        let borrowed = program.ownership.borrowing_lambdas.values().flatten();
        let returned = lets
            .unannotated()
            .flat_map(|value| Self::returned_by_closure(program, value));
        let tied = &program.ownership.regions.closure_forms().tied;
        Self {
            shared: SharedParameters::new(program, definitions),
            of_closures: (borrowed.copied().chain(returned))
                .filter(|parameter| !tied.contains(parameter))
                .collect(),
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
        let shared = self.shared.of(definition);
        match lifetime {
            TiedLifetime::Enclosing => self.of_closures.union(&shared).copied().collect(),
            TiedLifetime::EveryCaller if shared.is_empty() => self.of_closures.clone(),
            TiedLifetime::EveryCaller => FxHashSet::default(),
        }
    }
}
