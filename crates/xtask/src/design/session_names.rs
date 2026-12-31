use proc_macro2::{TokenStream, TokenTree};
use syn::visit::{self, Visit};
use syn::{Ident, ImplItemFn, ImplItemType, ItemImpl, ItemType, Macro, Type, UseName, UseRename};

use crate::parsed_source::ParsedSource;
use crate::ratchet::Counts;

pub struct SessionNames;

impl SessionNames {
    const SESSION: &str = "TypingSession";
    const SESSION_MODULE: &str = "crates/semantics/src/types/checker/typing_session";
    const FORM_SELECTION_FILE: &str = "crates/semantics/src/types/form_selection.rs";
    const FACTORY_FILE: &str = "crates/semantics/src/types/checker.rs";

    pub fn measure(sources: &[ParsedSource]) -> Counts {
        sources
            .iter()
            .map(|source| (source.file().to_string(), Self::count(source)))
            .collect()
    }

    fn count(source: &ParsedSource) -> usize {
        match source.file() {
            Self::FORM_SELECTION_FILE => {
                NamesOutsideMethods::count(source, SessionMethods::OfFormSelection)
            }
            Self::FACTORY_FILE => NamesOutsideMethods::count(source, SessionMethods::Factory),
            file if Self::is_in_session_module(file) => SessionAliases::count(source),
            _ => NamesAnywhere::count(source),
        }
    }

    fn is_in_session_module(file: &str) -> bool {
        file.strip_prefix(Self::SESSION_MODULE)
            .is_some_and(|rest| rest == ".rs" || rest.starts_with('/'))
    }
}

#[derive(Default)]
struct NamesAnywhere {
    count: usize,
}

impl NamesAnywhere {
    fn count(source: &ParsedSource) -> usize {
        let mut names = Self::default();
        names.visit_file(source.syntax());
        names.count
    }

    fn count_in_tokens(&mut self, tokens: TokenStream) {
        for token in tokens {
            match token {
                TokenTree::Ident(name) => self.count_name(&name),
                TokenTree::Group(group) => self.count_in_tokens(group.stream()),
                TokenTree::Punct(_) | TokenTree::Literal(_) => {}
            }
        }
    }

    fn count_name(&mut self, name: &Ident) {
        self.count += usize::from(name == SessionNames::SESSION);
    }
}

impl<'ast> Visit<'ast> for NamesAnywhere {
    fn visit_ident(&mut self, name: &'ast Ident) {
        self.count_name(name);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        visit::visit_macro(self, invocation);
        self.count_in_tokens(invocation.tokens.clone());
    }
}

#[derive(Default)]
struct SessionAliases {
    names: NamesAnywhere,
}

impl SessionAliases {
    fn count(source: &ParsedSource) -> usize {
        let mut aliases = Self::default();
        aliases.visit_file(source.syntax());
        aliases.names.count
    }
}

impl<'ast> Visit<'ast> for SessionAliases {
    fn visit_item_type(&mut self, alias: &'ast ItemType) {
        self.names.visit_item_type(alias);
    }

    fn visit_impl_item_type(&mut self, alias: &'ast ImplItemType) {
        self.names.visit_impl_item_type(alias);
    }

    fn visit_use_rename(&mut self, alias: &'ast UseRename) {
        self.names.visit_use_rename(alias);
    }
}

#[derive(Clone, Copy)]
enum SessionMethods {
    OfFormSelection,
    Factory,
}

impl SessionMethods {
    const FACTORY: &str = "session";

    fn include(self, method: &ImplItemFn) -> bool {
        match self {
            Self::OfFormSelection => true,
            Self::Factory => method.sig.ident == Self::FACTORY,
        }
    }

    fn belong_to(self, block: &ItemImpl) -> bool {
        block.trait_.is_none()
            && matches!(&*block.self_ty, Type::Path(owner) if owner
                .path
                .segments
                .last()
                .is_some_and(|segment| segment.ident == self.owner()))
    }

    fn owner(self) -> &'static str {
        match self {
            Self::OfFormSelection => "FormSelection",
            Self::Factory => "TypeChecker",
        }
    }
}

struct NamesOutsideMethods {
    methods: SessionMethods,
    in_owner: bool,
    names: NamesAnywhere,
}

impl NamesOutsideMethods {
    fn count(source: &ParsedSource, methods: SessionMethods) -> usize {
        let mut outside = Self {
            methods,
            in_owner: false,
            names: NamesAnywhere::default(),
        };
        outside.visit_file(source.syntax());
        outside.names.count
    }
}

impl<'ast> Visit<'ast> for NamesOutsideMethods {
    fn visit_ident(&mut self, name: &'ast Ident) {
        self.names.visit_ident(name);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        self.names.visit_macro(invocation);
    }

    fn visit_use_name(&mut self, _import: &'ast UseName) {}

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        let outer = std::mem::replace(&mut self.in_owner, self.methods.belong_to(block));
        visit::visit_item_impl(self, block);
        self.in_owner = outer;
    }

    fn visit_impl_item_fn(&mut self, method: &'ast ImplItemFn) {
        if !(self.in_owner && self.methods.include(method)) {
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
        const FORM_SELECTION: &str = "crates/semantics/src/types/form_selection.rs";
        const ALIASES: [&str; 3] = [
            "type Session<'s> = TypingSession<'s>;",
            "pub use typing_session::TypingSession as Session;",
            "impl Context for Form { type Session = TypingSession<'static>; }",
        ];

        fn names_in(file: &str, text: &str) -> Option<usize> {
            SessionNames::measure(&[ParsedSourceFixture::sample(file, text)])
                .get(file)
                .copied()
        }
    }

    #[test]
    fn a_form_that_names_the_session_is_counted() {
        let file = "crates/semantics/src/types/forms/conditional.rs";
        assert_eq!(Source::names_in(file, Source::FORM), Some(1));
        assert_eq!(Source::names_in(file, Source::IMPORT), Some(1));
        assert_eq!(Source::names_in(file, "struct Form;"), Some(0));
    }

    #[test]
    fn a_name_inside_a_macro_call_is_counted() {
        for file in [
            "crates/semantics/src/types/forms/conditional.rs",
            "crates/semantics/src/types/checker.rs",
            Source::FORM_SELECTION,
        ] {
            for text in [
                "typed_by!(TypingSession);",
                "typed_by!({ session: [TypingSession<'static>] });",
                "macro_rules! session { () => { TypingSession }; }",
            ] {
                assert_eq!(Source::names_in(file, text), Some(1), "{file}: {text}");
            }
        }
    }

    #[test]
    fn the_session_module_may_name_the_session_but_not_alias_it() {
        for file in [
            "crates/semantics/src/types/checker/typing_session.rs",
            "crates/semantics/src/types/checker/typing_session/child_typing.rs",
        ] {
            assert_eq!(Source::names_in(file, Source::FORM), Some(0), "{file}");
            for alias in Source::ALIASES {
                assert_eq!(Source::names_in(file, alias), Some(1), "{file}: {alias}");
            }
        }
    }

    #[test]
    fn a_method_of_the_form_selection_may_name_the_session() {
        let text = format!(
            "{} impl<'e> FormSelection<'e> {{ fn type_in(&self, session: &mut TypingSession<'_>) {{}} }}",
            Source::IMPORT
        );
        assert_eq!(Source::names_in(Source::FORM_SELECTION, &text), Some(0));
    }

    #[test]
    fn other_code_beside_the_form_selection_may_not_name_the_session() {
        let others = [
            Source::FORM,
            "impl Other { fn type_in(session: TypingSession<'_>) {} }",
            "impl Typing for FormSelection<'_> { fn type_in(session: TypingSession<'_>) {} }",
        ];
        for text in others.into_iter().chain(Source::ALIASES) {
            assert_eq!(
                Source::names_in(Source::FORM_SELECTION, text),
                Some(1),
                "{text}"
            );
        }
    }

    #[test]
    fn a_module_beside_the_session_may_not_name_the_session() {
        let file = "crates/semantics/src/types/checker/typing_session_reader.rs";
        assert_eq!(Source::names_in(file, Source::FORM), Some(1));
    }

    #[test]
    fn the_factory_may_import_and_build_the_session() {
        let text = format!(
            "{} impl TypeChecker {{ fn session(&mut self) -> TypingSession<'_> {{ TypingSession {{}} }} }}",
            Source::IMPORT
        );
        assert_eq!(
            Source::names_in("crates/semantics/src/types/checker.rs", &text),
            Some(0)
        );
    }

    #[test]
    fn the_checker_may_not_name_the_session_outside_the_factory() {
        for text in [
            "impl TypeChecker { fn check(session: TypingSession<'_>) {} }",
            "impl Other { fn session(session: TypingSession<'_>) {} }",
            "use typing_session::TypingSession as Session;",
            Source::FORM,
        ] {
            assert_eq!(
                Source::names_in("crates/semantics/src/types/checker.rs", text),
                Some(1),
                "{text}"
            );
        }
    }
}
