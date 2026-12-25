use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::bound_names::BoundNames;
use super::module_folder::ModuleFolder;
use super::project_rule::ProjectRule;
use super::rule_call::RuleCall;
use super::rule_failure::RuleFailure;
use super::rule_host::{ProgramFacts, RuleHost};
use super::rule_program::RuleProgram;
use super::spanned_forms::SpannedForms;
use crate::core::BindingArena;
use crate::diagnostic::Diagnostics;
use crate::expand::{MacroCallLookup, RuleEntry};
use crate::interpret::{StepBudget, Value};
use crate::reader::Form;
use crate::source::{SourceId, SourceMap, Span};

pub struct ProjectLinter<'p> {
    rules: &'p RuleProgram,
    sources: &'p SourceMap,
    names: BoundNames,
    bindings: BindingArena,
    origins: Rc<dyn MacroCallLookup>,
}

impl<'p> ProjectLinter<'p> {
    pub fn new(rules: &'p RuleProgram, sources: &'p SourceMap) -> Self {
        Self {
            rules,
            sources,
            names: BoundNames::new(FxHashMap::default()),
            bindings: BindingArena::default(),
            origins: <dyn MacroCallLookup>::empty(),
        }
    }

    pub fn rule_names(&self) -> Result<Vec<Form>, RuleFailure> {
        let first_source = Span::new(SourceId::new(0), 0..0);
        self.host()
            .listed_names(RuleEntry::ProjectRules, first_source)
            .map_err(|failure| self.rules.failure(failure, self.sources))
    }

    pub fn lint(
        &self,
        rules: Vec<ProjectRule>,
        folders: &[ModuleFolder],
    ) -> Result<Diagnostics, RuleFailure> {
        let Some(first) = folders.first() else {
            return Ok(Diagnostics::default());
        };
        let span = Self::span_of(first);
        let entries = SpannedForms::list(
            folders.iter().map(|folder| self.entry(folder)).collect(),
            span,
        );
        let mut host = self.host();
        for rule in rules {
            host.check_rule(self.call(rule, entries.clone(), span))
                .map_err(|failure| self.rules.failure(failure, self.sources))?;
        }
        Ok(host.into_warnings())
    }

    fn host(&self) -> RuleHost<'_> {
        let facts = ProgramFacts {
            names: &self.names,
            bindings: &self.bindings,
            origins: self.origins.as_ref(),
            sources: self.sources,
        };
        RuleHost::new(self.rules, facts)
    }

    fn call(&self, rule: ProjectRule, folders: Form, span: Span) -> RuleCall {
        let settings = rule
            .threshold
            .map(|threshold| SpannedForms::number(threshold.count().into(), span))
            .into_iter()
            .collect();
        let arguments = [rule.name, SpannedForms::list(settings, span), folders];
        RuleCall {
            entry: self.rules.entries().binding(RuleEntry::CheckProject),
            arguments: arguments.map(Value::Form).into(),
            span,
            step_limit: StepBudget::DEFAULT_LIMIT,
        }
    }

    fn entry(&self, folder: &ModuleFolder) -> Form {
        let span = Self::span_of(folder);
        let name = self.sources.file(folder.source).name();
        let parts = vec![
            SpannedForms::string(&name.into(), span),
            SpannedForms::number(folder.modules as i128, span),
        ];
        SpannedForms::list(parts, span)
    }

    fn span_of(folder: &ModuleFolder) -> Span {
        Span::new(folder.source, 0..0)
    }
}
