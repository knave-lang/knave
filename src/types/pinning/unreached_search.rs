use rustc_hash::FxHashSet;

use super::open_scheme::OpenScheme;
use super::unreached_functions::UnreachedFunctions;
use crate::core::BindingId;
use crate::types::graph::DefinitionGraph;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::{GenericParam, Scheme};
use crate::types::typed::{TypedDefinition, TypedExprKind, TypedProgram};

pub(super) struct UnreachedSearch<'s> {
    typed: &'s TypedProgram,
    graph: &'s DefinitionGraph<'s>,
}

impl<'s> UnreachedSearch<'s> {
    pub(super) fn new(typed: &'s TypedProgram, graph: &'s DefinitionGraph<'s>) -> Self {
        Self { typed, graph }
    }

    pub(super) fn found(&self) -> UnreachedFunctions {
        let functions = self.unreached();
        if functions.is_empty() {
            return UnreachedFunctions::default();
        }
        let callers: Vec<BindingId> = functions.iter().copied().collect();
        let used = self.graph.dependencies().reachable_from(&callers);
        let callees = (self.generic_functions())
            .filter(|definition| used.contains(&definition.binding))
            .map(|definition| (definition.binding, self.open_scheme(definition)));
        UnreachedFunctions::new(functions, callees.collect())
    }

    fn unreached(&self) -> FxHashSet<BindingId> {
        let reached = self.graph.dependencies().reachable_from(&self.roots());
        (self.graph.order())
            .filter(|definition| !reached.contains(definition))
            .collect()
    }

    fn roots(&self) -> Vec<BindingId> {
        let written = self.graph.reach().written_bodies().iter();
        match self.typed.entry_function {
            Some(entry) => written.chain([entry]).collect(),
            None => written.chain(self.definitions_of_one_type()).collect(),
        }
    }

    fn definitions_of_one_type(&self) -> impl Iterator<Item = BindingId> + '_ {
        let generic: FxHashSet<BindingId> = (self.generic_functions())
            .map(|definition| definition.binding)
            .collect();
        (self.graph.order()).filter(move |definition| !generic.contains(definition))
    }

    fn generic_functions(&self) -> impl Iterator<Item = &'s TypedDefinition> + use<'s> {
        (ProgramDefinitions::new(self.typed).iter()).filter(|definition| {
            matches!(definition.value.kind, TypedExprKind::Fn(_))
                && !definition.scheme.params.is_empty()
        })
    }

    fn open_scheme(&self, function: &TypedDefinition) -> OpenScheme {
        let params = function.scheme.params.iter();
        let literals = params.clone().filter_map(|param| {
            let literal = *self.typed.generic_origins.literals().get(&param.id)?;
            Some((param.id, literal))
        });
        let scheme = Scheme {
            params: (params.clone())
                .map(|param| self.with_implied_bounds(param))
                .collect(),
            lifetimes: function.scheme.lifetimes.clone(),
            body: function.scheme.body.clone(),
        };
        OpenScheme::new(scheme, literals.collect())
    }

    fn with_implied_bounds(&self, param: &GenericParam) -> GenericParam {
        let implied = self.typed.implied_bounds.get(&param.id);
        let mut param = param.clone();
        param.bounds.extend(implied.into_iter().flatten().cloned());
        param
    }
}
