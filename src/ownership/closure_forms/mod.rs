mod borrow_sources;
mod borrowing_argument;
mod call_borrows;
mod callback_input;
mod closure_needs;
mod closure_uses;
mod definition_borrows;
mod found_borrow;
mod instantiated_reach;
mod kept_parts;
mod local_verdicts;
mod passage;
mod reference_layers;
mod short_borrows;
mod signature_reach;
mod sought_borrow;
mod stored_argument;
mod value_parts;

use rustc_hash::FxHashSet;

use super::aliases::LetAliases;
use super::named_closure::NamedClosure;
use super::promoted_constants::PromotedConstants;
use super::regions::LendingClosures;
use super::signatures::SharedParameters;
use crate::core::BindingId;
use crate::types::{
    ClosureForms, DefinitionTable, ParameterRole, Parameterized, RecordedClosures, ReturnedValues,
    TypedDefinition, TypedExprKind, TypedLambda, TypedProgram,
};
use borrow_sources::BorrowSources;
use call_borrows::CallBorrows;
use closure_needs::ClosureNeeds;
use closure_uses::{ClosureUse, ClosureUses};
use definition_borrows::DefinitionBorrows;
use reference_layers::ReferenceLayers;

pub(super) struct ClosureFormChoice<'p> {
    program: &'p TypedProgram,
    lending: &'p LendingClosures,
    enclosing: SharedParameters<'p>,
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
            enclosing: SharedParameters::new(program, definitions),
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
        let enclosing = self.enclosing.of(definition);
        let borrows = DefinitionBorrows {
            sources: BorrowSources::in_definition(&definition.value),
            calls: &self.calls,
            values: ReturnedValues::new(self.program),
            layers: ReferenceLayers::new(self.program),
            constants: PromotedConstants::new(self.program),
            shares_a_lifetime: !enclosing.is_empty(),
            long_lived: enclosing
                .into_iter()
                .chain(self.lending_in(&aliases))
                .collect(),
        };
        let mut uses =
            ClosureUses::new(&aliases, &self.calls, &borrows.values).in_definition(definition);
        uses.extend(self.mixing_lifetimes(&aliases));
        let (tied, refused) = ClosureNeeds::new(&borrows, self.lending, uses).settled();
        if !refused.is_empty() {
            forms.refusing_definitions.insert(definition.binding);
            (forms.elided_parameters).extend(Self::elided_parameters(&borrows));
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
        (aliases.closures())
            .filter(|closure| {
                let written = self.lending_parameters(closure);
                !(self.lending.parameters_of(closure.lambda)).is_subset(&written)
            })
            .map(|closure| ClosureUse::NeedsAnyLength(closure.lambda))
            .collect()
    }

    fn lending_in(&self, aliases: &LetAliases) -> FxHashSet<BindingId> {
        (aliases.closures())
            .flat_map(|closure| self.lending_parameters(&closure))
            .collect()
    }

    fn lending_parameters(&self, closure: &NamedClosure) -> FxHashSet<BindingId> {
        if RecordedClosures::new(self.program).includes(&closure.bound.ty) {
            let regions = &self.program.ownership.regions;
            regions.of(ParameterRole::FlowsToResult, closure.lambda)
        } else {
            self.lending.parameters_of(closure.lambda)
        }
    }

    fn elided_parameters(borrows: &DefinitionBorrows) -> impl Iterator<Item = BindingId> {
        (borrows.sources.definition_parameters())
            .filter(|parameter| !borrows.long_lived.contains(parameter))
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
