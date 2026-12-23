mod borrow_sources;
mod call_borrows;
mod closure_needs;
mod closure_uses;
mod enclosing_lifetime;
mod reference_layers;
mod short_borrows;

use rustc_hash::FxHashSet;

use super::aliases::LetAliases;
use super::promoted_constants::PromotedConstants;
use super::regions::LendingClosures;
use crate::core::BindingId;
use crate::types::{
    ClosureForms, DefinitionTable, ParameterRole, Parameterized, RecordedClosures, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};
use borrow_sources::BorrowSources;
use call_borrows::CallBorrows;
use closure_needs::ClosureNeeds;
use closure_uses::{ClosureUse, ClosureUses};
use enclosing_lifetime::EnclosingLifetime;
use reference_layers::ReferenceLayers;
use short_borrows::DefinitionBorrows;

pub(super) struct ClosureFormChoice<'p> {
    program: &'p TypedProgram,
    lending: &'p LendingClosures,
    enclosing: EnclosingLifetime<'p>,
    calls: CallBorrows<'p>,
}

impl ClosureFormChoice<'_> {
    pub(super) fn of(program: &TypedProgram, lending: &LendingClosures) -> ClosureForms {
        if lending.definitions().is_empty() {
            return ClosureForms::default();
        }
        let definitions = &DefinitionTable::of(program);
        let choice = ClosureFormChoice {
            program,
            lending,
            enclosing: EnclosingLifetime::new(program, definitions),
            calls: CallBorrows::new(program, definitions),
        };
        let untied = ClosureForms {
            lending: lending.parameters().clone(),
            ..ClosureForms::default()
        };
        (lending.definitions().iter())
            .filter_map(|definition| definitions.definition(*definition))
            .fold(untied, |forms, definition| {
                choice.recorded_in(definition, forms)
            })
    }

    fn recorded_in(&self, definition: &TypedDefinition, mut forms: ClosureForms) -> ClosureForms {
        let aliases = LetAliases::unannotated_in(&definition.value);
        let enclosing = self.enclosing.parameters_taking_it(definition);
        let borrows = DefinitionBorrows {
            sources: BorrowSources::in_definition(&definition.value),
            calls: &self.calls,
            layers: ReferenceLayers::new(self.program),
            constants: PromotedConstants::new(self.program),
            shares_a_lifetime: !enclosing.is_empty(),
            long_lived: enclosing
                .into_iter()
                .chain(self.lending_in(&aliases))
                .collect(),
        };
        let mut uses = ClosureUses::new(&aliases, &self.calls).in_definition(definition);
        uses.extend(self.mixing_lifetimes(&aliases));
        let (tied, refused) = ClosureNeeds::new(&borrows, self.lending, uses).settled();
        if !refused.is_empty() {
            forms.refusing_definitions.insert(definition.binding);
            forms.elided_parameters.extend(borrows.elided_parameters());
        }
        forms.tied.extend(tied);
        forms.refused.extend(refused);
        for (name, bound) in aliases.entries() {
            if let TypedExprKind::Fn(closure) = &aliases.resolve(bound).kind {
                Self::record_name(&mut forms, name, closure);
            }
        }
        forms
    }

    fn mixing_lifetimes<'e>(&self, aliases: &LetAliases<'e>) -> Vec<ClosureUse<'e>> {
        (aliases.entries())
            .filter_map(|(_, bound)| match &bound.kind {
                TypedExprKind::Fn(closure) => Some((bound, closure)),
                _ => None,
            })
            .filter(|(bound, closure)| {
                let written = self.lending_parameters(bound, closure);
                !self
                    .lending
                    .parameters_of(closure.as_ref())
                    .is_subset(&written)
            })
            .map(|(_, closure)| ClosureUse::NeedsAnyLength(closure))
            .collect()
    }

    fn lending_in(&self, aliases: &LetAliases) -> FxHashSet<BindingId> {
        aliases
            .entries()
            .filter_map(|(_, bound)| match &bound.kind {
                TypedExprKind::Fn(closure) => Some(self.lending_parameters(bound, closure)),
                _ => None,
            })
            .flatten()
            .collect()
    }

    fn lending_parameters(&self, bound: &TypedExpr, closure: &TypedLambda) -> FxHashSet<BindingId> {
        if RecordedClosures::new(self.program).includes(&bound.ty) {
            let regions = &self.program.ownership.regions;
            regions.of(ParameterRole::FlowsToResult, closure)
        } else {
            self.lending.parameters_of(closure)
        }
    }

    fn record_name(forms: &mut ClosureForms, name: BindingId, closure: &TypedLambda) {
        let lent: Vec<usize> = closure
            .parameter_bindings()
            .enumerate()
            .filter(|(_, parameter)| forms.tied.contains(parameter))
            .map(|(position, _)| position)
            .collect();
        if !lent.is_empty() {
            forms.lent_positions.insert(name, lent);
        }
    }
}
