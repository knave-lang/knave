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
    pub(super) const ALL: [Self; 8] = [
        Self::Check,
        Self::CheckModule,
        Self::CheckProject,
        Self::Kept,
        Self::Names,
        Self::ProjectRules,
        Self::SourceRules,
        Self::Tests,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Check => "check-rule",
            Self::CheckModule => "check-module",
            Self::CheckProject => "check-project",
            Self::Kept => "kept-definition?",
            Self::Names => "rule-names",
            Self::ProjectRules => "project-rule-names",
            Self::SourceRules => "source-rule-names",
            Self::Tests => "test-functions",
        }
    }
}
