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
    pub(super) const NAMED: [(Self, &'static str); 9] = [
        (Self::Check, "check-rule"),
        (Self::CheckDefinition, "check-definition"),
        (Self::CheckModule, "check-module"),
        (Self::CheckSource, "check-source"),
        (Self::DefinitionRules, "definition-rule-names"),
        (Self::Kept, "kept-definition?"),
        (Self::Names, "rule-names"),
        (Self::SourceRules, "source-rule-names"),
        (Self::Tests, "test-functions"),
    ];

    pub fn name(self) -> &'static str {
        let (_, name) = Self::NAMED[self as usize];
        name
    }
}
