use super::rule_setting::RuleSetting;
use crate::diagnostic::DiagnosticCode;
use crate::source::Span;

#[derive(Debug, Default)]
pub struct LintTable {
    entries: Vec<LintEntry>,
}

#[derive(Debug)]
struct LintEntry {
    code: DiagnosticCode,
    setting: RuleSetting,
    span: Span,
}

impl LintTable {
    pub fn settings(&self) -> impl Iterator<Item = (&DiagnosticCode, RuleSetting)> {
        self.entries
            .iter()
            .map(|entry| (&entry.code, entry.setting))
    }

    pub(super) fn add(&mut self, code: DiagnosticCode, setting: RuleSetting, span: Span) {
        self.entries.push(LintEntry {
            code,
            setting,
            span,
        });
    }

    pub(super) fn span_of(&self, code: &DiagnosticCode) -> Option<Span> {
        self.entries
            .iter()
            .find(|entry| entry.code == *code)
            .map(|entry| entry.span)
    }
}
