use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::labeled_spans::LabeledSpans;
use super::loan_conflicts::LoanConflicts;
use super::loan_facts::LoanFacts;
use super::loan_names::LoanNames;
use super::walk_rules::WalkRules;
use crate::diagnostic::Diagnostics;
use crate::ownership::OwnershipChecker;
use crate::source::SourceMap;
use crate::types::{InstantiationReport, TypedLambda, TypedProgram, TypedSource};

pub struct LoanSource {
    program: TypedProgram,
    sources: SourceMap,
}

impl LoanSource {
    const FILE: &str = "fixture.knv";

    pub fn new(text: &str) -> Self {
        let mut program = TypedSource::expand(text).typed();
        OwnershipChecker::findings(&mut program, &InstantiationReport::default())
            .waived(&mut program);
        let mut sources = SourceMap::default();
        sources.add(Self::FILE, text);
        Self { program, sources }
    }

    pub fn report(&self) -> String {
        LoanFacts::of(&self.program).report(&self.sources)
    }

    pub fn line_of(&self, access: &str) -> String {
        self.report()
            .lines()
            .find(|line| line.contains(access))
            .unwrap_or_else(|| panic!("the report has a line with `{access}`:\n{}", self.report()))
            .trim()
            .to_string()
    }

    pub fn conflict_positions(&self) -> Vec<String> {
        let names = LoanNames::new(&self.program.bindings, &self.sources);
        let unlabeled = LabeledSpans::of(&Diagnostics::default());
        let (problems, _) = LoanConflicts::of(&self.program)
            .check(&unlabeled)
            .into_parts();
        ((&problems.into_diagnostics()).into_iter())
            .map(|conflict| names.position(conflict.primary().span()).to_string())
            .collect()
    }

    pub fn read_main<R>(&self, read: impl FnOnce(&BodyFacts<'_>, &LoanNames<'_>) -> R) -> R {
        self.walk_main(&WalkRules::of_places(&self.program), read)
    }

    pub fn program(&self) -> &TypedProgram {
        &self.program
    }

    pub fn walk_main<R>(
        &self,
        rules: &WalkRules<'_>,
        read: impl FnOnce(&BodyFacts<'_>, &LoanNames<'_>) -> R,
    ) -> R {
        let names = LoanNames::new(&self.program.bindings, &self.sources);
        read(&BodyWalk::new(rules).walk(self.main()), &names)
    }

    fn main(&self) -> &TypedLambda {
        LoanFacts::of(&self.program)
            .functions()
            .find_map(|(name, lambda)| (name == "main").then_some(lambda))
            .expect("the source defines `main`")
    }
}
