use crate::project::LintLevel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WarnedLints {
    #[default]
    Pass,
    Fail,
}

impl WarnedLints {
    pub fn applied_to(self, level: LintLevel) -> LintLevel {
        match (self, level) {
            (Self::Fail, LintLevel::Warn) => LintLevel::Deny,
            _ => level,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WarnedLints;
    use crate::project::LintLevel;

    const LEVELS: [LintLevel; 3] = [LintLevel::Allow, LintLevel::Warn, LintLevel::Deny];

    #[test]
    fn passing_warned_lints_keep_every_level() {
        assert_eq!(
            LEVELS.map(|level| WarnedLints::Pass.applied_to(level)),
            LEVELS
        );
    }

    #[test]
    fn failing_warned_lints_raise_warn_alone() {
        assert_eq!(
            LEVELS.map(|level| WarnedLints::Fail.applied_to(level)),
            [LintLevel::Allow, LintLevel::Deny, LintLevel::Deny]
        );
    }
}
