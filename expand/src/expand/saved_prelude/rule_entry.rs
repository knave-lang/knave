#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleEntry {
    Check,
    CheckModule,
    Kept,
    Names,
    SourceRules,
    Tests,
}

impl RuleEntry {
    pub(super) const ALL: [Self; 6] = [
        Self::Check,
        Self::CheckModule,
        Self::Kept,
        Self::Names,
        Self::SourceRules,
        Self::Tests,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Check => "check-rule",
            Self::CheckModule => "check-module",
            Self::Kept => "kept-definition?",
            Self::Names => "rule-names",
            Self::SourceRules => "source-rule-names",
            Self::Tests => "test-functions",
        }
    }
}
