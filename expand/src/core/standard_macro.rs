pub(super) struct StandardMacro;

impl StandardMacro {
    const CRATES: [&'static str; 3] = ["std", "core", "alloc"];

    pub(super) fn named_by<'t>(path: &[&'t str]) -> Option<&'t str> {
        match path {
            [name] => Some(name),
            [library, name] if Self::CRATES.contains(library) => Some(name),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StandardMacro;

    #[test]
    fn a_bare_name_or_a_path_of_the_standard_library_names_a_standard_macro() {
        for path in [
            &["vec"][..],
            &["std", "vec"],
            &["core", "vec"],
            &["alloc", "vec"],
        ] {
            assert_eq!(StandardMacro::named_by(path), Some("vec"), "{path:?}");
        }
    }

    #[test]
    fn a_path_of_another_crate_or_module_names_no_standard_macro() {
        for path in [
            &["other", "vec"][..],
            &["crate", "vec"],
            &["std", "vec", "vec"],
            &["other", "std", "vec"],
            &[],
        ] {
            assert_eq!(StandardMacro::named_by(path), None, "{path:?}");
        }
    }
}
