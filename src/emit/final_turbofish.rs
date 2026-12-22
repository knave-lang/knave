pub(super) struct FinalTurbofish<'t> {
    type_arguments: &'t str,
}

impl<'t> FinalTurbofish<'t> {
    pub(super) const OPENING: &'static str = "::<";
    const CLOSING: &'static str = ">(";

    pub(super) fn of(template: &'t str) -> Option<Self> {
        let (_, call) = template.rsplit_once(Self::OPENING)?;
        let (type_arguments, arguments) = call.split_once(Self::CLOSING)?;
        let arguments = arguments.strip_suffix(')')?;
        (!arguments.contains(['(', ')'])).then_some(Self { type_arguments })
    }

    pub(super) fn names(&self, type_parameter: &str) -> bool {
        self.type_arguments
            .contains(&format!("{{{type_parameter}}}"))
    }
}

#[cfg(test)]
mod tests {
    use super::FinalTurbofish;

    struct TurbofishFixture;

    impl TurbofishFixture {
        fn names_target(template: &str) -> bool {
            FinalTurbofish::of(template).is_some_and(|turbofish| turbofish.names("target"))
        }
    }

    #[test]
    fn a_final_turbofish_names_its_type_parameter() {
        assert!(TurbofishFixture::names_target("{0}.parse::<{target}>()"));
        assert!(TurbofishFixture::names_target(
            "convert::<{target}, _>({0})"
        ));
    }

    #[test]
    fn a_turbofish_of_another_type_parameter_does_not_name_it() {
        assert!(!TurbofishFixture::names_target("{0}.parse::<{other}>()"));
    }

    #[test]
    fn a_call_without_a_turbofish_has_none() {
        assert!(!TurbofishFixture::names_target("{0}.into()"));
    }

    #[test]
    fn a_turbofish_before_the_final_call_does_not_count() {
        assert!(!TurbofishFixture::names_target(
            "Vec::<{target}>::new().into_iter().sum()"
        ));
        assert!(!TurbofishFixture::names_target(
            "{0}.parse::<{target}>().into()"
        ));
        assert!(!TurbofishFixture::names_target(
            "{0}.parse::<{target}>().ok()?"
        ));
    }
}
