use super::problems::LintProblems;
use super::rule_host::RuleHost;
use super::rule_names::RuleNames;
use super::rule_target::RuleTarget;
use crate::diagnostic::Diagnostic;
use crate::interpret::Warnings;
use crate::source::Span;

pub struct TargetChecker<'c, 'h> {
    host: &'c mut RuleHost<'h>,
    rules: RuleNames,
    step_limit: u64,
}

impl<'c, 'h> TargetChecker<'c, 'h> {
    pub fn new(
        host: &'c mut RuleHost<'h>,
        module: Span,
        step_limit: u64,
    ) -> Result<Self, Diagnostic> {
        Ok(Self {
            rules: RuleNames::listed(host, module)?,
            host,
            step_limit,
        })
    }

    pub fn reads_source(&self) -> bool {
        !self.rules.run_over_source().is_empty()
    }

    pub fn check(&mut self, target: &RuleTarget) -> Result<(), Diagnostic> {
        let skipped = self.skipped_rules(target)?;
        if !skipped.is_empty() {
            let warning = LintProblems::rule_skipped(&skipped, target.name(), target.span());
            self.host.report_warning(warning);
        }
        Ok(())
    }

    fn skipped_rules(&mut self, target: &RuleTarget) -> Result<Vec<String>, Diagnostic> {
        let mut skipped = Vec::new();
        for run in target.runs(&self.rules, self.step_limit) {
            match self.host.check_rule(run.call) {
                Ok(()) => {}
                Err(failure) if RuleHost::passed_budget(&failure) => {
                    skipped.extend(run.rules.iter().map(ToString::to_string));
                }
                Err(failure) => return Err(failure),
            }
        }
        Ok(skipped)
    }
}
