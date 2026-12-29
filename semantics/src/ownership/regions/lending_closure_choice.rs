use rustc_hash::FxHashMap;

use super::closure_ties::ClosureTies;
use super::covered_definition::CoveredDefinition;
use super::lending_closures::LendingClosures;
use super::meeting_values::MeetingValues;
use super::result_borrows::ResultBorrows;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::{DefinitionTable, TypedProgram};

pub(super) struct LendingClosureChoice<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    flows: &'a ResultBorrows<'a>,
    lending: LendingClosures,
}

impl<'a> LendingClosureChoice<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        definitions: &'a DefinitionTable<'a>,
        flows: &'a ResultBorrows<'a>,
    ) -> Self {
        Self {
            program,
            definitions,
            flows,
            lending: LendingClosures::default(),
        }
    }

    pub(super) fn among(mut self, covered: &[CoveredDefinition]) -> LendingClosures {
        for definition in covered {
            if !definition.closures.is_empty() {
                self.choose_in(definition);
            }
        }
        self.lending
    }

    fn choose_in(&mut self, covered: &CoveredDefinition) {
        let definition = covered.definition;
        let aliases = LetAliases::unannotated_in(&definition.value);
        let ties = ClosureTies::new(self.flows, &aliases, self.definitions);
        let meeting =
            MeetingValues::in_value(self.definitions, self.program, &aliases).of(&definition.value);
        let names: FxHashMap<LambdaAddress, BindingId> = (aliases.closures())
            .map(|closure| (LambdaAddress::of(closure.lambda), closure.name))
            .collect();
        for closure in &covered.closures {
            let Some(name) = names.get(&LambdaAddress::of(closure.lambda)) else {
                continue;
            };
            let parameters = ties.of(closure.lambda, closure.ty, &self.lending);
            if meeting.include(*name, closure.ty) {
                self.lending.add_meeting(definition.binding, &parameters);
            } else {
                self.lending.add(definition.binding, &parameters);
            }
        }
    }
}
