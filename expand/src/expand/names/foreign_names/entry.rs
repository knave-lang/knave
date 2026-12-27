use std::rc::Rc;

use crate::core::{BindingId, Namespace};
use crate::expand::bindings::Bindings;
use crate::mangle::NameMangler;
use crate::reader::{Form, FormKind, Symbol};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ForeignAdvice {
    Rename { purpose: Option<Rc<str>> },
    Help(Rc<str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Spelling {
    Stated,
    SameIdentifier,
}

pub(super) struct ForeignEntry {
    term: Symbol,
    language: Rc<str>,
    advice: ForeignAdvice,
    name: Symbol,
    names_a_type: bool,
    reads_as_identifier: bool,
}

impl ForeignEntry {
    pub(super) const NOTE: &'static str = "foreign-names";
    const IDENTIFIER_READING: &'static str = "identifier";
    const HELP: &'static str = "help";

    pub(super) fn for_unknown_names(note: &Form) -> Option<Self> {
        let (given, statement) = note.as_list()?.split_last()?;
        if !given.as_list()?.is_empty() {
            return None;
        }
        Self::stated_by(statement)
    }

    fn stated_by(statement: &[Form]) -> Option<Self> {
        let [name, term, language, reading, advice] = statement else {
            return None;
        };
        let (term, names_a_type) = Self::term_of(term)?;
        Some(Self {
            term,
            language: Self::text(language)?,
            advice: Self::advice_of(advice)?,
            name: name.as_symbol()?.clone(),
            names_a_type,
            reads_as_identifier: reading.as_symbol()?.name() == Self::IDENTIFIER_READING,
        })
    }

    pub(super) fn term_name(&self) -> Rc<str> {
        self.term.shared_name()
    }

    pub(super) fn language(&self) -> Rc<str> {
        Rc::clone(&self.language)
    }

    pub(super) fn advice(&self) -> &ForeignAdvice {
        &self.advice
    }

    pub(super) fn stated_name(&self) -> Rc<str> {
        self.name.shared_name()
    }

    pub(super) fn written_as(&self, written: &str) -> Option<Spelling> {
        if self.name.name() == Self::separated(written) {
            Some(Spelling::Stated)
        } else if self.reads_as_identifier_of(written) {
            Some(Spelling::SameIdentifier)
        } else {
            None
        }
    }

    fn reads_as_identifier_of(&self, written: &str) -> bool {
        let stated = self.name.name();
        self.reads_as_identifier
            && stated.contains(char::is_alphabetic)
            && NameMangler::value(stated) == NameMangler::value(&Self::separated(written))
    }

    pub(super) fn term_visible_from(
        &self,
        unknown: &Symbol,
        namespace: Namespace,
        bindings: Bindings<'_>,
    ) -> Option<BindingId> {
        let stated = self
            .term_namespaces()
            .iter()
            .find_map(|namespace| bindings.resolve(&self.term, *namespace))?;
        let visible = bindings.resolve(&self.term_beside(unknown), namespace)?;
        (visible == stated).then_some(stated)
    }

    fn term_namespaces(&self) -> &'static [Namespace] {
        if self.names_a_type {
            &[Namespace::Type]
        } else {
            &[Namespace::Value, Namespace::Type]
        }
    }

    fn term_beside(&self, unknown: &Symbol) -> Symbol {
        Symbol::with_scopes(self.term_name(), unknown.scopes().clone())
    }

    fn separated(name: &str) -> String {
        name.replace("::", "/").replace('_', "-")
    }

    fn term_of(form: &Form) -> Option<(Symbol, bool)> {
        match form.as_list() {
            Some([_, name]) => Some((name.as_symbol()?.clone(), true)),
            _ => Some((form.as_symbol()?.clone(), false)),
        }
    }

    fn advice_of(form: &Form) -> Option<ForeignAdvice> {
        let (kind, text) = form.as_list()?.split_first()?;
        let text = text.first().and_then(Self::text);
        if kind.as_symbol()?.name() == Self::HELP {
            text.map(ForeignAdvice::Help)
        } else {
            Some(ForeignAdvice::Rename { purpose: text })
        }
    }

    fn text(form: &Form) -> Option<Rc<str>> {
        match form.kind() {
            FormKind::String(text) => Some(Rc::clone(text)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Reader;
    use crate::source::SourceMap;

    struct NoteFixture;

    impl NoteFixture {
        fn entry(note: &str) -> Option<ForeignEntry> {
            let mut sources = SourceMap::default();
            let source = sources.add("note", note);
            let forms = Reader::new(sources.file(source))
                .read()
                .expect("the note reads");
            ForeignEntry::for_unknown_names(&forms[0])
        }

        fn named(name: &str, reading: &str) -> ForeignEntry {
            Self::entry(&format!("({name} area \"Tern\" {reading} (purpose) ())"))
                .expect("the note states a name")
        }
    }

    #[test]
    fn a_name_that_reads_as_an_identifier_matches_each_spelling_of_it() {
        let entry = NoteFixture::named("tern-wing", "identifier");
        let matches =
            ["tern-wing", "tern_wing", "tern_wing!"].map(|written| entry.written_as(written));
        assert_eq!(
            matches,
            [
                Some(Spelling::Stated),
                Some(Spelling::Stated),
                Some(Spelling::SameIdentifier)
            ]
        );
    }

    #[test]
    fn a_name_that_reads_by_spelling_matches_no_added_mark() {
        let entry = NoteFixture::named("tern-wing", "spelling");
        let matches = ["tern_wing", "tern_wing!"].map(|written| entry.written_as(written));
        assert_eq!(matches, [Some(Spelling::Stated), None]);
    }

    #[test]
    fn an_operator_matches_only_its_own_spelling() {
        let entry = NoteFixture::named("^", "identifier");
        let matches = ["^", "caret"].map(|written| entry.written_as(written));
        assert_eq!(matches, [Some(Spelling::Stated), None]);
    }

    #[test]
    fn a_note_with_a_given_type_answers_no_unknown_name() {
        let note = "(tern area \"Tern\" spelling (purpose) (nest))";
        assert!(NoteFixture::entry(note).is_none());
    }

    #[test]
    fn a_note_of_another_shape_states_no_name() {
        let notes = [
            "tern",
            "(tern area)",
            "(tern area \"Tern\" spelling (purpose) nest)",
            "(3 area \"Tern\" spelling (purpose) ())",
            "(tern 3 \"Tern\" spelling (purpose) ())",
            "(tern (type 3) \"Tern\" spelling (purpose) ())",
            "(tern area 3 spelling (purpose) ())",
            "(tern area \"Tern\" 3 (purpose) ())",
            "(tern area \"Tern\" spelling purpose ())",
            "(tern area \"Tern\" spelling () ())",
            "(tern area \"Tern\" spelling (3) ())",
            "(tern area \"Tern\" spelling (help) ())",
        ];
        assert!(notes.iter().all(|note| NoteFixture::entry(note).is_none()));
    }
}
