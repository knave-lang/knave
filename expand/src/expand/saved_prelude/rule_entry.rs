#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleEntry {
    Check,
    CheckModule,
    CheckProject,
    Kept,
    Names,
    ProjectRules,
    SourceRules,
    Tests,
}

impl RuleEntry {
    pub(super) const NAMED: [(Self, &'static str); 8] = [
        (Self::Check, "check-rule"),
        (Self::CheckModule, "check-module"),
        (Self::CheckProject, "check-project"),
        (Self::Kept, "kept-definition?"),
        (Self::Names, "rule-names"),
        (Self::ProjectRules, "project-rule-names"),
        (Self::SourceRules, "source-rule-names"),
        (Self::Tests, "test-functions"),
    ];

    pub fn name(self) -> &'static str {
        let (_, name) = Self::NAMED[self as usize];
        name
    }
}
