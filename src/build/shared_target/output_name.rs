use std::path::Path;

pub struct OutputName<'n> {
    stem: &'n str,
    unit: &'n str,
}

impl<'n> OutputName<'n> {
    const UNIT_DIGITS: usize = 16;
    const DIRECTORY_DIGITS: usize = 8;
    const LIBRARY_PREFIX: &'static str = "lib";
    const TEMPORARY_PREFIXES: [&'static str; 2] = ["rustc", "rmeta"];
    const TEMPORARY_CHARACTERS: usize = 6;

    pub fn parse(file_name: &'n str) -> Option<Self> {
        let (stem, unit) = Self::without_extensions(file_name).rsplit_once('-')?;
        Self::is_hash(unit, Self::UNIT_DIGITS).then_some(Self { stem, unit })
    }

    pub fn unit_of(path: &'n Path) -> Option<&'n str> {
        path.iter()
            .rev()
            .filter_map(|part| part.to_str())
            .find_map(Self::parse)
            .map(|name| name.unit)
    }

    pub fn is_compiler_temporary(file_name: &str) -> bool {
        Self::TEMPORARY_PREFIXES
            .iter()
            .filter_map(|prefix| file_name.strip_prefix(prefix))
            .any(|random| {
                random.len() == Self::TEMPORARY_CHARACTERS
                    && random.bytes().all(|byte| byte.is_ascii_alphanumeric())
            })
    }

    pub fn unit(&self) -> &'n str {
        self.unit
    }

    pub fn stem(&self) -> &'n str {
        self.stem
    }

    pub fn programs(&self, profile: &str) -> Vec<String> {
        Self::programs_of_stem(profile, self.stem)
    }

    pub fn copied_programs(profile: &str, file_name: &str) -> Vec<String> {
        Self::programs_of_stem(profile, Self::without_extensions(file_name))
    }

    pub fn program(profile: &str, target_name: &str) -> String {
        format!("{profile}-{}", target_name.replace('-', "_"))
    }

    fn programs_of_stem(profile: &str, stem: &str) -> Vec<String> {
        let crate_name = stem.replace('-', "_");
        let ends_with_directory_hash = crate_name
            .rsplit_once('_')
            .is_some_and(|(_, hash)| Self::is_hash(hash, Self::DIRECTORY_DIGITS));
        if !ends_with_directory_hash {
            return Vec::new();
        }
        [
            Some(crate_name.as_str()),
            crate_name.strip_prefix(Self::LIBRARY_PREFIX),
        ]
        .into_iter()
        .flatten()
        .map(|name| Self::program(profile, name))
        .collect()
    }

    fn without_extensions(file_name: &str) -> &str {
        file_name.split('.').next().unwrap_or(file_name)
    }

    fn is_hash(text: &str, digits: usize) -> bool {
        text.len() == digits && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::OutputName;

    #[test]
    fn a_unit_is_the_hash_that_ends_a_name() {
        let name = OutputName::parse("libserde_core-0265404a0478bb6b.rlib");
        assert_eq!(name.map(|name| name.unit()), Some("0265404a0478bb6b"));
    }

    #[test]
    fn a_name_without_a_whole_hash_has_no_unit() {
        for file_name in ["rmetaAbCd", "app-1437e349", "app-3dw4fop5ncnlsaaa"] {
            assert!(OutputName::parse(file_name).is_none(), "{file_name}");
        }
    }

    #[test]
    fn a_compiler_temporary_has_a_known_prefix_and_six_random_characters() {
        assert!(OutputName::is_compiler_temporary("rustcDnDbc2"));
        assert!(OutputName::is_compiler_temporary("rmetaSRcF0H"));
        for file_name in ["rustcDnDbc", "rustc-nDbc2", "otherDnDbc2"] {
            assert!(!OutputName::is_compiler_temporary(file_name), "{file_name}");
        }
    }

    #[test]
    fn the_unit_of_a_path_is_its_innermost() {
        let path = Path::new("/target-0000000000000000/debug/build/zmij-f4cd7b1504cc8058/out");
        assert_eq!(OutputName::unit_of(path), Some("f4cd7b1504cc8058"));
    }

    #[test]
    fn a_program_library_keeps_a_name_that_starts_with_lib() {
        assert_eq!(
            OutputName::copied_programs("debug", "library_1437e349.d"),
            ["debug-library_1437e349", "debug-rary_1437e349"]
        );
    }

    #[test]
    fn a_dependency_names_no_program() {
        let name = OutputName::parse("libserde-0265404a0478bb6b.rlib").expect("a unit name");
        assert!(name.programs("debug").is_empty());
    }
}
