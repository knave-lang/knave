use super::read_back_table::ReadBackTable;
use crate::core::CoreModule;
use crate::reader::{Form, Reader};
use crate::source::SourceMap;

#[derive(Default)]
pub struct WrittenForms {
    table: ReadBackTable,
}

impl WrittenForms {
    pub fn of(module: &CoreModule, sources: &SourceMap) -> Vec<Form> {
        let forms = Reader::new(sources.file(module.source))
            .read()
            .expect("the source of an expanded module reads");
        let mut written = Self::default();
        written.add_all(&forms);
        written.table.into_entries()
    }

    fn add_all(&mut self, forms: &[Form]) {
        for form in forms {
            self.add(form);
        }
    }

    fn add(&mut self, form: &Form) {
        match form.as_list() {
            Some(items) => self.add_list(form, items),
            None => self.table.leaf(form),
        }
    }

    fn add_list(&mut self, list: &Form, items: &[Form]) {
        let row = self.table.open();
        self.add_all(items);
        self.table.close(row, list);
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
            WrittenForms::of(source.program().entry_module(), source.sources())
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
                "((defn area () (+ 1 2)) -1 0 none 0)",
                "(defn 0 1 none 0)",
                "(area 0 1 none 0)",
                "(() 0 1 none 0)",
                "((+ 1 2) 0 1 none 0)",
                "(+ 4 2 none 0)",
                "(1 4 2 none 0)",
                "(2 4 2 none 0)",
            ]
        );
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
            ["((def one 1) -1 0 none 0)", "((def two 2) -1 0 none 0)"]
        );
    }

    #[test]
    fn a_macro_definition_is_held_too() {
        let entries = WrittenFixture::entries("(defrule twice ((n) (* 2 n)))");
        assert_eq!(entries[0], "((defrule twice ((n) (* 2 n))) -1 0 none 0)");
    }
}
