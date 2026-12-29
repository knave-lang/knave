use std::ops::ControlFlow;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::learned_facts::LearnedFacts;
use super::refused_run::RefusedRun;
use super::round_facts::RoundFacts;
use crate::core::BindingId;
use crate::expand::Program;
use crate::types::checker::TypeChecker;
use crate::types::checker::probe_round::ProbeRound;
use crate::types::checker::probe_round::pattern_round::PatternRound;
use crate::types::copy::InferredCopies;
use crate::types::field_copies::CopyContext;
use crate::types::graph::DefinitionGraph;
use crate::types::inherited_rules::InheritedRules;
use crate::types::macros::MacroOrigins;
use crate::types::open_annotations::OpenAnnotations;
use crate::types::open_read_settlement::OpenReadSettlement;
use crate::types::reports::PatternTypes;
use crate::types::scheme_environment::SchemeEnvironment;
use crate::types::settlement::PrivateReadVerdict;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;
use crate::types::{DroppedInlineSchemes, InlineSchemes};

#[derive(Default)]
pub struct RunRules {
    pub changed_structs: FxHashSet<BindingId>,
    pub inferred_copies: InferredCopies,
    pub pins: FxHashMap<BindingId, Type>,
    pub inherited: InheritedRules,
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
    ) -> Result<CheckedRun, RefusedRun> {
        let (program, facts) = self.settle::<Inline>(learned)?;
        let mut learned = facts.learned().clone();
        (learned.sites_mut()).judge_private_reads(PrivateReadVerdict::of_a_passed_run());
        Ok(CheckedRun { program, learned })
    }

    pub fn failing_alone(&self, candidates: &FxHashSet<BindingId>) -> Vec<BindingId> {
        let Ok((_, facts)) = self.settle::<DroppedInlineSchemes>(&LearnedFacts::default()) else {
            return Vec::new();
        };
        let checker = self.checker::<DroppedInlineSchemes>(&facts);
        ProbeRound::new(self.program, self.graph, &facts).failing_alone(checker, candidates)
    }

    pub fn pattern_types(&self) -> PatternTypes {
        let facts = RoundFacts::default();
        let checker = self.checker::<DroppedInlineSchemes>(&facts);
        PatternRound::new(self.program, self.graph, checker).types(&facts)
    }

    fn settle<Inline: InlineSchemes>(
        &self,
        learned: &LearnedFacts,
    ) -> Result<(TypedProgram, RoundFacts), RefusedRun> {
        let mut facts = RoundFacts::starting_from(learned.clone(), self.rules.inherited.copies());
        loop {
            let ended =
                (self.checker::<Inline>(&facts)).check_program(self.program, self.graph, &facts);
            facts.find_unreached_once(&ended, self.graph);
            let round =
                (ended.recording(facts.learned().unreached())).settled(self.program, self.graph);
            let settled = OpenReadSettlement::new(self.program, self.graph, &facts).after(round);
            match settled.next() {
                ControlFlow::Break(Ok(program)) => return Ok((program, facts)),
                ControlFlow::Break(Err(diagnostics)) => {
                    return Err(RefusedRun {
                        diagnostics,
                        unreached: facts.learned().unreached().clone(),
                    });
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
        checker.schemes =
            SchemeEnvironment::new(self.rules.pins.clone(), learned.unreached().functions());
        checker.collected.literals =
            (self.rules.inherited).literal_state(&self.rules.inferred_copies);
        checker.deferred.vector_bases = learned.sites().vector_bases().clone();
        checker.deferred.open_annotations = OpenAnnotations::new(
            Rc::clone(learned.sites().settled_reads()),
            learned.sites().private_reads().judged().clone(),
        );
        checker.collected.copies = CopyContext::new(Rc::clone(facts.copies()));
        checker.collected.call_origins =
            MacroOrigins::new(Rc::clone(&self.program.macro_calls.origins));
        checker
    }
}
