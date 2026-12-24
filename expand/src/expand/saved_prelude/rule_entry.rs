#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleEntry {
    Check,
    CheckDefinition,
    CheckModule,
    CheckSource,
    DefinitionRules,
    Kept,
    Names,
    SourceRules,
    Tests,
}

impl RuleEntry {
    pub(super) const ALL: [Self; 9] = [
        Self::Check,
        Self::CheckDefinition,
        Self::CheckModule,
        Self::CheckSource,
        Self::DefinitionRules,
        Self::Kept,
        Self::Names,
        Self::SourceRules,
        Self::Tests,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Check => "check-rule",
            Self::CheckDefinition => "check-definition",
            Self::CheckModule => "check-module",
            Self::CheckSource => "check-source",
            Self::DefinitionRules => "definition-rule-names",
            Self::Kept => "kept-definition?",
            Self::Names => "rule-names",
            Self::SourceRules => "source-rule-names",
            Self::Tests => "test-functions",
        }
    }
}
