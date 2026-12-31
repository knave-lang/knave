use super::problems::LintProblems;
use crate::diagnostic::Diagnostic;
use crate::interpret::Value;
use crate::reader::Form;
use crate::source::Span;

pub struct ListedNames;

impl ListedNames {
    pub fn of_entry(entry: &str, value: &Value, span: Span) -> Result<Vec<Form>, Diagnostic> {
        let names = value
            .to_form()
            .ok()
            .flatten()
            .and_then(|list| list.as_list().map(<[Form]>::to_vec))
            .filter(|names| names.iter().all(|name| name.as_symbol().is_some()));
        names.ok_or_else(|| LintProblems::malformed_names(entry, span))
    }
}

#[cfg(test)]
mod tests {
    use super::ListedNames;
    use crate::diagnostic::DiagnosticCode;
    use crate::interpret::Value;
    use crate::reader::{Form, FormKind, Symbol};
    use crate::source::{SourceId, Span};

    struct NamesFixture;

    impl NamesFixture {
        const ENTRY: &str = "rule-names";

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..0)
        }

        fn form(kind: FormKind) -> Form {
            Form::new(kind, Self::span())
        }

        fn names(items: Vec<Form>) -> Value {
            Value::Form(Self::form(FormKind::List(items.into())))
        }

        fn symbol(name: &str) -> Form {
            Self::form(FormKind::Symbol(Symbol::new(name)))
        }
    }

    #[test]
    fn a_list_of_symbols_is_a_list_of_names() {
        let value = NamesFixture::names(vec![NamesFixture::symbol("unused-binding")]);
        let names = ListedNames::of_entry(NamesFixture::ENTRY, &value, NamesFixture::span())
            .expect("the names read");
        assert_eq!(names.len(), 1);
    }

    #[test]
    fn a_name_that_is_no_symbol_is_reported() {
        let value = NamesFixture::names(vec![NamesFixture::form(FormKind::String("x".into()))]);
        let failure = ListedNames::of_entry(NamesFixture::ENTRY, &value, NamesFixture::span())
            .expect_err("a string is no name");
        assert_eq!(failure.code(), Some(&DiagnosticCode::COMPILE_TIME_ERROR));
    }

    #[test]
    fn a_value_that_is_no_list_is_reported() {
        let value = Value::Form(NamesFixture::symbol("unused-binding"));
        assert!(ListedNames::of_entry(NamesFixture::ENTRY, &value, NamesFixture::span()).is_err());
    }
}
