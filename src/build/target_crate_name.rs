use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TargetCrateName {
    name: String,
}

impl TargetCrateName {
    const TARGET_SEPARATOR: &str = "-";
    const CRATE_SEPARATOR: &str = "_";

    pub fn of(target: &str) -> Self {
        Self {
            name: target.replace(Self::TARGET_SEPARATOR, Self::CRATE_SEPARATOR),
        }
    }

    pub fn suffix(&self) -> Option<&str> {
        let (_, suffix) = self.name.rsplit_once(Self::CRATE_SEPARATOR)?;
        Some(suffix)
    }

    pub fn without_prefix(&self, prefix: &str) -> Option<Self> {
        self.name.strip_prefix(prefix).map(Self::of)
    }
}

impl fmt::Display for TargetCrateName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::TargetCrateName;

    #[test]
    fn a_target_and_its_crate_have_one_name() {
        assert_eq!(
            TargetCrateName::of("app-tests-1437e349").to_string(),
            "app_tests_1437e349"
        );
        assert_eq!(
            TargetCrateName::of("fake-shapes"),
            TargetCrateName::of("fake_shapes")
        );
    }
}
