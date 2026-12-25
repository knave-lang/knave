use super::entry_forms::EntryForms;
use super::row_index::RowIndex;
use super::symbol_role::SymbolRole;
use super::table_entry::TableEntry;
use crate::core::CoreModule;
use crate::reader::{Form, Reader};
use crate::source::{SourceMap, Span};

pub struct WrittenForms<'s> {
    sources: &'s SourceMap,
    forms: EntryForms,
    entries: Vec<Form>,
}

#[derive(Clone, Copy)]
struct Place {
    parent: Option<RowIndex>,
    depth: usize,
}

impl<'s> WrittenForms<'s> {
    pub fn entries_of(module: &CoreModule, sources: &'s SourceMap) -> Vec<Form> {
        let forms = Reader::new(sources.file(module.source))
            .read()
            .expect("the source of an expanded module reads");
        let mut written = Self {
            sources,
            forms: EntryForms::default(),
            entries: Vec::new(),
        };
        written.add_all(&forms, Place::TOP_LEVEL);
        written.entries
    }

    fn add_all(&mut self, forms: &[Form], place: Place) {
        for form in forms {
            self.add(form, place);
        }
    }

    fn add(&mut self, form: &Form, place: Place) {
        let row = RowIndex::new(self.entries.len());
        let entry = self.forms.form_of(TableEntry {
            form: form.clone(),
            parent: place.parent,
            depth: place.depth,
            role: SymbolRole::Neither,
            read_count: 0,
            line_count: Some(self.lines_of(form.span())),
        });
        self.entries.push(entry);
        self.add_all(form.as_list().unwrap_or_default(), place.inside(row));
    }

    fn lines_of(&self, span: Span) -> usize {
        let first = self.sources.locations().start_of(span).line();
        let last = self.sources.locations().start_of(span.end()).line();
        last - first + 1
    }
}

impl Place {
    const TOP_LEVEL: Self = Self {
        parent: None,
        depth: 0,
    };

    fn inside(self, row: RowIndex) -> Self {
        Self {
            parent: Some(row),
            depth: self.depth + 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenForms;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::reader::Form;

    struct WrittenFixture;

    impl WrittenFixture {
        fn entries(text: &str) -> Vec<String> {
            let source = ExpandedSource::expand(text);
            WrittenForms::entries_of(source.program().entry_module(), source.sources())
                .iter()
                .map(Form::to_string)
                .collect()
        }
    }

    #[test]
    fn a_macro_call_is_held_as_written() {
        assert_eq!(
            WrittenFixture::entries("(defn area () (+ 1 2))"),
            [
                "((defn area () (+ 1 2)) -1 0 none 0 1)",
                "(defn 0 1 none 0 1)",
                "(area 0 1 none 0 1)",
                "(() 0 1 none 0 1)",
                "((+ 1 2) 0 1 none 0 1)",
                "(+ 4 2 none 0 1)",
                "(1 4 2 none 0 1)",
                "(2 4 2 none 0 1)",
            ]
        );
    }

    #[test]
    fn an_entry_counts_the_lines_from_its_first_character_to_its_last() {
        let entries = WrittenFixture::entries("\n(defn one ()\n  \"a\n b\"\n  1\n) (def two 2)\n");
        assert!(entries[0].ends_with(" -1 0 none 0 5)"), "{entries:?}");
        assert!(entries[4].ends_with(" 0 1 none 0 2)"), "{entries:?}");
        assert_eq!(entries[6], "((def two 2) -1 0 none 0 1)");
    }

    #[test]
    fn each_top_level_form_has_no_parent() {
        let entries = WrittenFixture::entries("(def one 1)\n(def two 2)");
        let top_level: Vec<&String> = entries
            .iter()
            .filter(|entry| entry.contains(" -1 0 "))
            .collect();
        assert_eq!(
            top_level,
            ["((def one 1) -1 0 none 0 1)", "((def two 2) -1 0 none 0 1)"]
        );
    }

    #[test]
    fn a_macro_definition_is_held_too() {
        let entries = WrittenFixture::entries("(defrule twice ((n) (* 2 n)))");
        assert_eq!(entries[0], "((defrule twice ((n) (* 2 n))) -1 0 none 0 1)");
    }
}
