use std::fmt;

use crate::build::directory_hash::DirectoryHash;
use crate::build::target_crate_name::TargetCrateName;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProgramName {
    profile: String,
    crate_name: TargetCrateName,
}

impl ProgramName {
    const LIBRARY_PREFIX: &str = "lib";
    const PROFILE_SEPARATOR: char = '-';

    pub fn of(profile: &str, target_name: &str) -> Self {
        Self::new(profile, TargetCrateName::of(target_name))
    }

    pub fn parse(text: &str) -> Option<Self> {
        let (profile, crate_name) = text.rsplit_once(Self::PROFILE_SEPARATOR)?;
        Some(Self::of(profile, crate_name))
    }

    pub fn all_that_wrote(profile: &str, crate_name: TargetCrateName) -> Vec<Self> {
        if !crate_name.suffix().is_some_and(DirectoryHash::has_digits) {
            return Vec::new();
        }
        let library = crate_name.without_prefix(Self::LIBRARY_PREFIX);
        [Some(crate_name), library]
            .into_iter()
            .flatten()
            .map(|name| Self::new(profile, name))
            .collect()
    }

    pub fn profile(&self) -> &str {
        &self.profile
    }

    fn new(profile: &str, crate_name: TargetCrateName) -> Self {
        Self {
            profile: profile.to_string(),
            crate_name,
        }
    }
}

impl fmt::Display for ProgramName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}{}{}",
            self.profile,
            Self::PROFILE_SEPARATOR,
            self.crate_name
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ProgramName, TargetCrateName};

    #[test]
    fn a_program_library_keeps_a_name_that_starts_with_lib() {
        assert_eq!(
            ProgramName::all_that_wrote("debug", TargetCrateName::of("library_1437e349")),
            [
                ProgramName::of("debug", "library_1437e349"),
                ProgramName::of("debug", "rary_1437e349")
            ]
        );
    }

    #[test]
    fn a_dependency_names_no_program() {
        for stem in ["libserde", "serde_ad", "serde_internal", "deadbeef"] {
            assert!(
                ProgramName::all_that_wrote("debug", TargetCrateName::of(stem)).is_empty(),
                "{stem}"
            );
        }
    }

    #[test]
    fn a_program_name_reads_back_as_it_is_written() {
        let program = ProgramName::of("fake-profile", "app-1437e349");
        assert_eq!(program.to_string(), "fake-profile-app_1437e349");
        assert_eq!(
            ProgramName::parse("fake-profile-app_1437e349"),
            Some(program)
        );
        assert_eq!(ProgramName::parse("app_1437e349"), None);
    }
}
