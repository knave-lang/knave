pub struct ProgramName;

impl ProgramName {
    const DIRECTORY_DIGITS: usize = 8;
    const LIBRARY_PREFIX: &str = "lib";
    const PROFILE_SEPARATOR: char = '-';

    pub fn of(profile: &str, target_name: &str) -> String {
        format!(
            "{profile}{}{}",
            Self::PROFILE_SEPARATOR,
            target_name.replace('-', "_")
        )
    }

    pub fn profile_of(program: &str) -> &str {
        program
            .split_once(Self::PROFILE_SEPARATOR)
            .map_or(program, |(profile, _)| profile)
    }

    pub fn all_that_wrote(profile: &str, stem: &str) -> Vec<String> {
        let crate_name = stem.replace('-', "_");
        if !Self::ends_with_directory_hash(&crate_name) {
            return Vec::new();
        }
        [
            Some(crate_name.as_str()),
            crate_name.strip_prefix(Self::LIBRARY_PREFIX),
        ]
        .into_iter()
        .flatten()
        .map(|name| Self::of(profile, name))
        .collect()
    }

    fn ends_with_directory_hash(crate_name: &str) -> bool {
        crate_name.rsplit_once('_').is_some_and(|(_, hash)| {
            hash.len() == Self::DIRECTORY_DIGITS
                && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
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
        for stem in ["libserde", "serde_ad", "serde_internal"] {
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
