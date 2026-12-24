#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleEntry {
    Check,
    CheckModule,
    CheckSource,
    Kept,
    Names,
    SourceRules,
    Tests,
}

impl RuleEntry {
    pub(super) const ALL: [Self; 7] = [
        Self::Check,
        Self::CheckModule,
        Self::CheckSource,
        Self::Kept,
        Self::Names,
        Self::SourceRules,
        Self::Tests,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Check => "check-rule",
            Self::CheckModule => "check-module",
            Self::CheckSource => "check-source",
            Self::Kept => "kept-definition?",
            Self::Names => "rule-names",
            Self::SourceRules => "source-rule-names",
            Self::Tests => "test-functions",
        }
    }
}
