use rustc_hash::FxHashSet;

use crate::expand::{OpenNames, PatternName, Program, ReachNode};
use crate::types::{CheckRun, DefinitionGraph, PatternTypes, RunRules};

pub struct MisreadPatterns {
    types: PatternTypes,
}

impl MisreadPatterns {
    pub fn new(types: PatternTypes) -> Self {
        Self { types }
    }

    pub fn past_errors(program: &Program) -> Self {
        let graph = DefinitionGraph::of(program);
        let run = CheckRun::new(program, &graph, RunRules::default());
        Self::new(run.pattern_types())
    }

    pub fn users(&self, names: &OpenNames) -> FxHashSet<ReachNode> {
        let patterns = names.patterns().iter();
        patterns
            .filter(|pattern| self.may_name_a_case(pattern))
            .map(|pattern| pattern.user)
            .collect()
    }

    fn may_name_a_case(&self, pattern: &PatternName) -> bool {
        let binder = pattern.binder;
        binder.is_some_and(|binder| self.types.may_be_a_case(binder, &pattern.name))
    }
}
