pub struct CompilerTemporary;

impl CompilerTemporary {
    const PREFIXES: [&str; 2] = ["rustc", "rmeta"];
    const RANDOM_CHARACTERS: usize = 6;

    pub fn has_name(file_name: &str) -> bool {
        Self::PREFIXES
            .iter()
            .filter_map(|prefix| file_name.strip_prefix(prefix))
            .any(Self::is_random_part)
    }

    fn is_random_part(text: &str) -> bool {
        text.len() == Self::RANDOM_CHARACTERS
            && text.bytes().all(|byte| byte.is_ascii_alphanumeric())
    }
}

#[cfg(test)]
mod tests {
    use super::CompilerTemporary;

    #[test]
    fn a_name_has_a_known_prefix_and_six_random_characters() {
        assert!(CompilerTemporary::has_name("rustcDnDbc2"));
        assert!(CompilerTemporary::has_name("rmetaSRcF0H"));
        for file_name in ["rustcDnDbc", "rustc-nDbc2", "otherDnDbc2"] {
            assert!(!CompilerTemporary::has_name(file_name), "{file_name}");
        }
    }
}
