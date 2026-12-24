use super::form_table::FormTable;
use super::spanned_forms::SpannedForms;
use crate::core::CoreModule;
use crate::reader::{Form, Reader};
use crate::source::{SourceMap, Span};

#[derive(Default)]
pub struct WrittenSource {
    entries: Vec<Form>,
    line_count: usize,
}

impl WrittenSource {
    pub fn of(module: &CoreModule, sources: &SourceMap) -> Self {
        let file = sources.file(module.source);
        let forms = Reader::new(file)
            .read()
            .expect("the source of an expanded module reads");
        let mut table = FormTable::default();
        Self::add_all(&mut table, &forms);
        Self {
            entries: table
                .into_entries()
                .iter()
                .map(|entry| Self::measured(entry, sources))
                .collect(),
            line_count: file.text().lines().count(),
        }
    }

    pub fn line_count(&self) -> usize {
        self.line_count
    }

    pub fn into_entries(self) -> Vec<Form> {
        self.entries
    }

    fn measured(entry: &Form, sources: &SourceMap) -> Form {
        let span = entry.span();
        let mut parts = entry
            .as_list()
            .expect("an entry of a table is a list")
            .to_vec();
        parts.push(SpannedForms::number(
            Self::lines_of(span, sources) as i128,
            span,
        ));
        SpannedForms::list(parts, span)
    }

    fn lines_of(span: Span, sources: &SourceMap) -> usize {
        let first = sources.start_position(span).line();
        let last = sources.start_position(span.end()).line();
        last - first + 1
    }

    fn add_all(table: &mut FormTable, forms: &[Form]) {
        for form in forms {
            Self::add(table, form);
        }
    }

    fn add(table: &mut FormTable, form: &Form) {
        match form.as_list() {
            Some(items) => Self::add_list(table, form, items),
            None => table.leaf(form),
        }
    }

    fn add_list(table: &mut FormTable, list: &Form, items: &[Form]) {
        let row = table.open();
        Self::add_all(table, items);
        table.close(row, list);
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenSource;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::reader::Form;

    struct WrittenFixture;

    impl WrittenFixture {
        fn line_count(text: &str) -> usize {
            let source = ExpandedSource::expand(text);
            WrittenSource::of(source.program().entry_module(), source.sources()).line_count()
        }

        fn entries(text: &str) -> Vec<String> {
            let source = ExpandedSource::expand(text);
            WrittenSource::of(source.program().entry_module(), source.sources())
                .into_entries()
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
    fn a_source_counts_each_line_of_its_file() {
        assert_eq!(WrittenFixture::line_count("(def one 1)"), 1);
        assert_eq!(WrittenFixture::line_count("(def one 1)\n"), 1);
        assert_eq!(WrittenFixture::line_count("; one\n\n(def one 1)\n\n"), 4);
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
