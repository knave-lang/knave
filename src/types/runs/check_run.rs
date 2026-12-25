use std::ops::ControlFlow;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::learned_facts::LearnedFacts;
use super::round_facts::RoundFacts;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::types::checker::TypeChecker;
use crate::types::checker::probe_round::ProbeRound;
use crate::types::copy::InferredCopies;
use crate::types::graph::DefinitionGraph;
use crate::types::literal_defaults::LiteralDefaults;
use crate::types::literal_parameters::LiteralParameters;
use crate::types::literal_state::LiteralState;
use crate::types::macro_origins::MacroOrigins;
use crate::types::open_annotations::OpenAnnotations;
use crate::types::open_read_settlement::OpenReadSettlement;
use crate::types::scheme_environment::SchemeEnvironment;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;
use crate::types::{DroppedInlineSchemes, InlineSchemes};

#[derive(Default)]
pub struct RunRules {
    pub changed_structs: FxHashSet<BindingId>,
    pub inferred_copies: InferredCopies,
    pub pins: FxHashMap<BindingId, Type>,
    pub literal_defaults: LiteralDefaults,
    pub default_literal_parameters: bool,
}

pub struct CheckRun<'r> {
    program: &'r Program,
    graph: &'r DefinitionGraph<'r>,
    rules: RunRules,
}

pub struct CheckedRun {
    pub program: TypedProgram,
    pub learned: LearnedFacts,
}

impl<'r> CheckRun<'r> {
    pub fn new(program: &'r Program, graph: &'r DefinitionGraph<'r>, rules: RunRules) -> Self {
        Self {
            program,
            graph,
            rules,
        }
    }

    pub fn check<Inline: InlineSchemes>(
        &self,
        learned: &LearnedFacts,
    ) -> Result<CheckedRun, Diagnostics> {
        let (program, facts) = self.settle::<Inline>(learned)?;
        Ok(CheckedRun {
            program,
            learned: facts.into_learned(),
        })
    }

    pub fn failing_alone(&self, candidates: &FxHashSet<BindingId>) -> Vec<BindingId> {
        let Ok((_, facts)) = self.settle::<DroppedInlineSchemes>(&LearnedFacts::default()) else {
            return Vec::new();
        };
        let checker = self.checker::<DroppedInlineSchemes>(&facts);
        ProbeRound::new(self.program, self.graph, &facts).failing_alone(checker, candidates)
    }

    fn settle<Inline: InlineSchemes>(
        &self,
        learned: &LearnedFacts,
    ) -> Result<(TypedProgram, RoundFacts), Diagnostics> {
        let mut facts = RoundFacts::starting_from(learned.clone());
        loop {
            let round =
                (self.checker::<Inline>(&facts)).check_program(self.program, self.graph, &facts);
            let reads = facts.learned().settled_reads();
            let settled = OpenReadSettlement::new(self.program, self.graph, reads).after(round);
            match settled.next() {
                ControlFlow::Break(checked) => {
                    return checked.map(|program| (program, facts));
                }
                ControlFlow::Continue((growth, checking)) => facts.grow(growth, checking),
            }
        }
    }

    fn checker<Inline: InlineSchemes>(&self, facts: &RoundFacts) -> TypeChecker {
        let mut checker = TypeChecker::new::<Inline>(self.program.bindings.clone());
        let learned = facts.learned();
        checker.records.checking = facts.checking().with_another_round();
        checker.records.changed_structs = self.rules.changed_structs.clone();
        checker.schemes = SchemeEnvironment::new(self.rules.pins.clone());
        checker.collected.literals = self.literals();
        checker.deferred.vector_bases = learned.vector_bases().clone();
        checker.deferred.open_annotations =
            OpenAnnotations::new(Rc::clone(learned.settled_reads()));
        checker.collected.call_origins = MacroOrigins::new(Rc::clone(&self.program.call_origins));
        checker
    }

    fn literals(&self) -> LiteralState {
        let parameters = if self.rules.default_literal_parameters {
            LiteralParameters::Default
        } else {
            LiteralParameters::KeepOpen
        };
        LiteralState::new(
            self.rules.literal_defaults.clone(),
            self.rules.inferred_copies.clone(),
            parameters,
        )
    }
}
