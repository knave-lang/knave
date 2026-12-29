use std::rc::Rc;

use super::bindings::Bindings;
use super::duplicate_definitions::DuplicateDefinitions;
use super::noted_terms::NotedTerms;
use super::problems::ExpandProblems;
use crate::core::{BindingId, Namespace};
use crate::diagnostic::{Diagnostic, SimilarName};
use crate::reader::Symbol;

pub(super) struct DocumentedTerms<'t> {
    bindings: Bindings<'t>,
    duplicates: &'t DuplicateDefinitions,
    noted: NotedTerms,
}

impl<'t> DocumentedTerms<'t> {
    const TERM_NAMESPACES: [Namespace; 2] = [Namespace::Value, Namespace::Type];

    pub(super) fn new(
        bindings: Bindings<'t>,
        duplicates: &'t DuplicateDefinitions,
        noted: NotedTerms,
    ) -> Self {
        Self {
            bindings,
            duplicates,
            noted,
        }
    }

    pub(super) fn undefined(&self) -> Vec<Diagnostic> {
        self.noted
            .iter()
            .filter(|noted| !self.defines(&noted.term))
            .filter(|noted| !self.reported_as_duplicate(&noted.term))
            .map(|noted| {
                ExpandProblems::undefined_documented_term(
                    noted.term.name(),
                    noted.span,
                    self.closest_own_definition(&noted.term),
                )
            })
            .collect()
    }

    fn reported_as_duplicate(&self, term: &Symbol) -> bool {
        self.noted.is_duplicate(term, self.duplicates)
    }

    fn defines(&self, term: &Symbol) -> bool {
        Self::TERM_NAMESPACES
            .into_iter()
            .filter_map(|namespace| self.bindings.resolve(term, namespace))
            .any(|binding| self.is_own(binding))
    }

    fn closest_own_definition(&self, term: &Symbol) -> Option<Rc<str>> {
        if self.resolves(term) {
            return None;
        }
        let is_own = |_: &str, binding| self.is_own(binding);
        let closest_in_each_namespace = Self::TERM_NAMESPACES
            .into_iter()
            .filter_map(|namespace| self.bindings.closest_visible(term, namespace, is_own));
        SimilarName::closest_accepted(term.name(), closest_in_each_namespace, |_| true)
            .map(Rc::from)
    }

    fn resolves(&self, term: &Symbol) -> bool {
        Self::TERM_NAMESPACES
            .into_iter()
            .any(|namespace| self.bindings.resolve(term, namespace).is_some())
    }

    fn is_own(&self, binding: BindingId) -> bool {
        self.noted
            .belongs_to(self.bindings.definition_module(binding))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::DocumentedTerms;
    use crate::core::ModulePath;
    use crate::diagnostic::Diagnostic;
    use crate::expand::module_notes::NotesCheckpoint;
    use crate::expand::{Expander, FixtureRuntime};
    use crate::modules::ModuleSources;
    use crate::source::{SourceId, SourceMap, Span};

    struct TermsFixture {
        sources: SourceMap,
        entry: SourceId,
    }

    impl TermsFixture {
        const MODULE: &str = "terms";
        const DOCUMENT_USE: &str = "(use prelude/macros document docstring)\n";

        fn new(program: &str) -> Self {
            let mut sources = SourceMap::default();
            let entry = sources.add(Self::MODULE, format!("{}{program}", Self::DOCUMENT_USE));
            Self { sources, entry }
        }

        fn undefined(&mut self) -> Vec<Diagnostic> {
            self.with_terms(|terms| terms.undefined())
        }

        fn with_terms<T>(&mut self, read: impl FnOnce(&DocumentedTerms<'_>) -> T) -> T {
            let entry = self.entry;
            let mut expander = Expander::new(
                &mut self.sources,
                ModuleSources::new(PathBuf::new(), PathBuf::new()),
                &FixtureRuntime,
            );
            let module = expander.load_source_module(ModulePath::new(Self::MODULE), &[entry]);
            read(&expander.documented_terms(module, NotesCheckpoint::START))
        }

        fn undefined_names(&mut self) -> Vec<String> {
            self.undefined()
                .iter()
                .map(|diagnostic| self.text(diagnostic.primary().span()))
                .collect()
        }

        fn suggestions(&mut self) -> Vec<Option<String>> {
            self.undefined()
                .iter()
                .map(|diagnostic| {
                    diagnostic
                        .helps()
                        .iter()
                        .find_map(|help| help.suggestion())
                        .map(|suggestion| suggestion.edits()[0].replacement().to_string())
                })
                .collect()
        }

        fn text(&self, span: Span) -> String {
            self.sources.file(span.source()).text()[span.range()].to_string()
        }
    }

    #[test]
    fn a_function_the_module_defines_is_documented() {
        let mut fixture =
            TermsFixture::new("(defn twice (x) (* 2 x))\n(document (twice x) \"Doubles.\")\n");
        assert!(fixture.undefined().is_empty());
    }

    #[test]
    fn a_type_the_module_defines_is_documented() {
        let mut fixture =
            TermsFixture::new("(defstruct cell :row i64)\n(document cell \"A cell.\")\n");
        assert!(fixture.undefined().is_empty());
    }

    #[test]
    fn an_unbound_term_is_undefined_at_its_name() {
        let mut fixture = TermsFixture::new("(document (nope) \"Says nothing.\")\n");
        assert_eq!(fixture.undefined_names(), ["nope"]);
    }

    #[test]
    fn a_misspelled_term_suggests_the_closest_own_definition() {
        let mut fixture = TermsFixture::new("(defn greet () 1)\n(document (gret) \"Says hi.\")\n");
        assert_eq!(fixture.suggestions(), [Some("greet".to_string())]);
    }

    #[test]
    fn a_term_bound_by_another_module_suggests_nothing() {
        let mut fixture = TermsFixture::new("(defn printlm () 1)\n(document (println) \"x\")\n");
        assert_eq!(fixture.suggestions(), [None]);
    }

    #[test]
    fn a_definition_that_collides_with_an_import_is_not_undefined() {
        let mut fixture =
            TermsFixture::new("(def docstring (fn () 2))\n(document docstring \"Mine.\")\n");
        assert!(fixture.undefined().is_empty());
    }
}
