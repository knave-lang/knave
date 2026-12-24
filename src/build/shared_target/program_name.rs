use crate::build::directory_hash::DirectoryHash;
use crate::build::target_crate_name::TargetCrateName;

pub struct ProgramName;

impl ProgramName {
    const LIBRARY_PREFIX: &str = "lib";
    const PROFILE_SEPARATOR: char = '-';

    pub fn of(profile: &str, target_name: &str) -> String {
        format!(
            "{profile}{}{}",
            Self::PROFILE_SEPARATOR,
            TargetCrateName::of(target_name)
        )
    }

    pub fn profile_of(program: &str) -> &str {
        program
            .split_once(Self::PROFILE_SEPARATOR)
            .map_or(program, |(profile, _)| profile)
    }

    pub fn all_that_wrote(profile: &str, stem: &str) -> Vec<String> {
        let crate_name = TargetCrateName::of(stem);
        if !crate_name.suffix().is_some_and(DirectoryHash::has_digits) {
            return Vec::new();
        }
        let library = crate_name.without_prefix(Self::LIBRARY_PREFIX);
        [Some(crate_name), library]
            .into_iter()
            .flatten()
            .map(|name| Self::of(profile, &name.to_string()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::ProgramName;

    #[test]
    fn a_program_library_keeps_a_name_that_starts_with_lib() {
        assert_eq!(
            ProgramName::all_that_wrote("debug", "library_1437e349"),
            ["debug-library_1437e349", "debug-rary_1437e349"]
        );
    }

    #[test]
    fn a_dependency_names_no_program() {
        for stem in ["libserde", "serde_ad", "serde_internal", "deadbeef"] {
            assert!(
                ProgramName::all_that_wrote("debug", stem).is_empty(),
                "{stem}"
            );
        }
    }

    #[test]
    fn a_program_names_its_profile() {
        let program = ProgramName::of("release", "app-1437e349");
        assert_eq!(program, "release-app_1437e349");
        assert_eq!(ProgramName::profile_of(&program), "release");
    }
}
