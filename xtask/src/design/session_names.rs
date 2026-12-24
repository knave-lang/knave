use syn::visit::{self, Visit};
use syn::{Ident, ImplItemFn, UseName};

use crate::parsed_source::ParsedSource;
use crate::ratchet::Counts;

pub struct SessionNames;

impl SessionNames {
    const SESSION: &str = "TypingSession";
    const SESSION_MODULE: &str = "src/types/checker/typing_session";
    const FORM_SELECTION: &str = "src/types/form_selection.rs";
    const FACTORY_FILE: &str = "src/types/checker.rs";
    const FACTORY: &str = "session";

    pub fn measure(sources: &[ParsedSource]) -> Counts {
        sources
            .iter()
            .filter(|source| !Self::may_name_the_session(source.file()))
            .map(|source| (source.file().to_string(), Self::count(source)))
            .collect()
    }

    fn may_name_the_session(file: &str) -> bool {
        file == Self::FORM_SELECTION
            || file
                .strip_prefix(Self::SESSION_MODULE)
                .is_some_and(|rest| rest == ".rs" || rest.starts_with('/'))
    }

    fn count(source: &ParsedSource) -> usize {
        if source.file() == Self::FACTORY_FILE {
            let mut names = NamesOutsideFactory::default();
            names.visit_file(source.syntax());
            names.count
        } else {
            let mut names = NamesAnywhere::default();
            names.visit_file(source.syntax());
            names.count
        }
    }
}

#[derive(Default)]
struct NamesAnywhere {
    count: usize,
}

impl<'ast> Visit<'ast> for NamesAnywhere {
    fn visit_ident(&mut self, name: &'ast Ident) {
        self.count += usize::from(name == SessionNames::SESSION);
    }
}

#[derive(Default)]
struct NamesOutsideFactory {
    count: usize,
}

impl<'ast> Visit<'ast> for NamesOutsideFactory {
    fn visit_ident(&mut self, name: &'ast Ident) {
        self.count += usize::from(name == SessionNames::SESSION);
    }

    fn visit_use_name(&mut self, _import: &'ast UseName) {}

    fn visit_impl_item_fn(&mut self, method: &'ast ImplItemFn) {
        if method.sig.ident != SessionNames::FACTORY {
            visit::visit_impl_item_fn(self, method);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SessionNames;
    use crate::parsed_source::ParsedSourceFixture;

    struct Source;

    impl Source {
        const IMPORT: &str = "use typing_session::TypingSession;";
        const FORM: &str = "struct Form { session: TypingSession<'static> }";

        fn names_in(file: &str, text: &str) -> Option<usize> {
            SessionNames::measure(&[ParsedSourceFixture::sample(file, text)])
                .get(file)
                .copied()
        }
    }

    #[test]
    fn a_form_that_names_the_session_is_counted() {
        let file = "src/types/forms/conditional.rs";
        assert_eq!(Source::names_in(file, Source::FORM), Some(1));
        assert_eq!(Source::names_in(file, Source::IMPORT), Some(1));
        assert_eq!(Source::names_in(file, "struct Form;"), Some(0));
    }

    #[test]
    fn the_form_selection_and_the_session_module_may_name_the_session() {
        for file in [
            "src/types/form_selection.rs",
            "src/types/checker/typing_session.rs",
            "src/types/checker/typing_session/child_typing.rs",
        ] {
            assert_eq!(Source::names_in(file, Source::FORM), None, "{file}");
        }
    }

    #[test]
    fn a_module_beside_the_session_may_not_name_the_session() {
        let file = "src/types/checker/typing_session_reader.rs";
        assert_eq!(Source::names_in(file, Source::FORM), Some(1));
    }

    #[test]
    fn the_factory_may_import_and_build_the_session() {
        let text = format!(
            "{} impl TypeChecker {{ fn session(&mut self) -> TypingSession<'_> {{ TypingSession {{}} }} }}",
            Source::IMPORT
        );
        assert_eq!(Source::names_in("src/types/checker.rs", &text), Some(0));
    }

    #[test]
    fn the_checker_may_not_name_the_session_outside_the_factory() {
        for text in [
            "impl TypeChecker { fn check(session: TypingSession<'_>) {} }",
            "use typing_session::TypingSession as Session;",
            Source::FORM,
        ] {
            assert_eq!(
                Source::names_in("src/types/checker.rs", text),
                Some(1),
                "{text}"
            );
        }
    }
}
