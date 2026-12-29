mod block_temporaries;
mod borrow_depth;
mod borrow_layers;
mod borrow_question;
mod borrow_site;
mod borrow_source;
mod borrow_verdicts;
mod borrowing_argument;
mod bound_local;
mod call_borrows;
mod callback_input;
mod closure_needs;
mod closure_uses;
mod definition_borrows;
mod ending_block;
mod ending_blocks;
mod found_borrow;
mod input_borrow;
mod instantiated_reach;
mod judgement;
mod kept_parts;
mod lasting_places;
mod lending_arguments;
mod lending_closure_use;
mod lending_value;
mod local_sources;
mod passage;
mod passed_argument;
mod searched_borrow;
mod sharing_positions;
mod short_borrow_search;
mod shortness_decision;
mod signature_lenders;
mod signature_lifetimes;
mod signature_reach;
mod sought_borrow;
mod stored_argument;
mod tie_search;
mod tied_call;
mod value_lenders;
mod value_position;
mod verdict_search;
mod written_signatures;

use rustc_hash::{FxHashMap, FxHashSet};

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
use block_temporaries::BlockTemporaries;
use borrow_layers::BorrowLayers;
use call_borrows::CallBorrows;
use closure_needs::ClosureNeeds;
use closure_uses::ClosureUses;
use definition_borrows::DefinitionBorrows;
use lending_closure_use::LendingClosureUse;
use local_sources::LocalSources;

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
            enclosing: SharedParameters::new(program),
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
            sources: LocalSources::in_definition(&definition.value),
            calls: &self.calls,
            values: ReturnedValues::new(self.program),
            aliases: &aliases,
            layers: BorrowLayers::new(self.program),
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
        let lending_out_temporaries = BlockTemporaries::new(self.program, &borrows, self.lending)
            .parameters_of_their_closures(definition, &uses);
        let (tied, refused) = ClosureNeeds::new(&borrows, self.lending, uses)
            .refusing(lending_out_temporaries)
            .settled();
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

    fn mixing_lifetimes<'e>(&self, aliases: &LetAliases<'e>) -> Vec<LendingClosureUse<'e>> {
        (aliases.closures())
            .filter(|closure| {
                let written = self.lending_parameters(closure);
                !(self.lending.parameters_of(closure.lambda)).is_subset(&written)
            })
            .map(|closure| LendingClosureUse::NeedsAnyLength(closure.lambda))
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
        let (lent, one_lifetime): (Vec<_>, Vec<_>) = closure
            .parameter_bindings()
            .enumerate()
            .filter(|(_, parameter)| forms.lending.contains(parameter))
            .partition(|(_, parameter)| forms.tied.contains(parameter));
        Self::record_positions(&mut forms.lent_positions, name, lent);
        Self::record_positions(&mut forms.one_lifetime_positions, name, one_lifetime);
    }

    fn record_positions(
        positions: &mut FxHashMap<BindingId, Vec<usize>>,
        name: BindingId,
        parameters: Vec<(usize, BindingId)>,
    ) {
        if !parameters.is_empty() {
            let of_name = (parameters.into_iter())
                .map(|(position, _)| position)
                .collect();
            positions.insert(name, of_name);
        }
    }
}
