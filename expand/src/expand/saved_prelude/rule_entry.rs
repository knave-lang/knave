#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleEntry {
    Check,
    CheckModule,
    Kept,
    Names,
    Tests,
}

impl RuleEntry {
    pub(super) const ALL: [Self; 5] = [
        Self::Check,
        Self::CheckModule,
        Self::Kept,
        Self::Names,
        Self::Tests,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Check => "check-rule",
            Self::CheckModule => "check-module",
            Self::Kept => "kept-definition?",
            Self::Names => "rule-names",
            Self::Tests => "test-functions",
        }
    }
}
