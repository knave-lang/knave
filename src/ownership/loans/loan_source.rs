use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::loan_facts::LoanFacts;
use super::loan_names::LoanNames;
use super::loan_rules::LoanRules;
use crate::ownership::OwnershipChecker;
use crate::source::SourceMap;
use crate::types::{TypedExprKind, TypedLambda, TypedProgram, TypedSource};

pub struct LoanSource {
    program: TypedProgram,
    sources: SourceMap,
}

impl LoanSource {
    const FILE: &str = "fixture.knv";

    pub fn new(text: &str) -> Self {
        let mut program = TypedSource::expand(text).typed();
        OwnershipChecker::waived(&mut program);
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

    pub fn read_main<R>(&self, read: impl FnOnce(&BodyFacts<'_>, &LoanNames<'_>) -> R) -> R {
        let rules = LoanRules::of(&self.program);
        let names = LoanNames::new(&self.program.bindings, &self.sources);
        read(&BodyWalk::new(&rules).walk(self.main()), &names)
    }

    fn main(&self) -> &TypedLambda {
        self.program
            .entry_module()
            .definitions
            .iter()
            .filter(|definition| self.program.bindings.get(definition.binding).name() == "main")
            .find_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.as_ref()),
                _ => None,
            })
            .expect("the source defines `main`")
    }
}
