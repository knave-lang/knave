use crate::expand::binder_form::BinderForm;
use crate::reader::Form;

pub(in crate::expand) struct DefParts<'form> {
    pub(in crate::expand) binder: &'form Form,
    pub(in crate::expand) value: Option<&'form Form>,
}

impl<'form> DefParts<'form> {
    pub(in crate::expand) fn of(form: &'form Form) -> Option<Self> {
        let (binder, value) = match form.as_list()? {
            [_, binder] => (binder, None),
            [_, binder, value, ..] => (binder, Some(value)),
            _ => return None,
        };
        BinderForm::of(binder).name.as_symbol()?;
        Some(Self { binder, value })
    }

    pub(in crate::expand) fn names_binder(&self, binder: &Form) -> bool {
        BinderForm::of(self.binder).name.as_symbol() == BinderForm::of(binder).name.as_symbol()
    }
}

#[cfg(test)]
mod tests {
    use super::DefParts;
    use crate::reader::{Form, Reader};
    use crate::source::SourceMap;

    struct DefFixture;

    impl DefFixture {
        fn form(text: &str) -> Form {
            let mut sources = SourceMap::default();
            let source = sources.add("def", text);
            let forms = Reader::new(sources.file(source)).read();
            let mut forms = forms.unwrap_or_else(|_| panic!("`{text}` reads"));
            forms.remove(0)
        }

        fn parts(text: &str) -> Option<(String, Option<String>)> {
            let form = Self::form(text);
            DefParts::of(&form)
                .map(|parts| (parts.binder.to_string(), parts.value.map(Form::to_string)))
        }

        fn names_binder(text: &str, binder: &str) -> bool {
            let form = Self::form(text);
            let parts = DefParts::of(&form).expect("the form names a binder");
            parts.names_binder(&Self::form(binder))
        }
    }

    #[test]
    fn a_def_splits_into_its_binder_and_its_value() {
        let parts = DefFixture::parts("(def (limit i64) 3)");
        assert_eq!(parts, Some(("(limit i64)".into(), Some("3".into()))));
    }

    #[test]
    fn a_def_with_no_value_keeps_its_binder() {
        let parts = DefFixture::parts("(def limit)");
        assert_eq!(parts, Some(("limit".into(), None)));
    }

    #[test]
    fn a_def_that_names_nothing_has_no_parts() {
        assert_eq!(DefFixture::parts("(def)"), None);
        assert_eq!(DefFixture::parts("(def 3 4)"), None);
        assert_eq!(DefFixture::parts("limit"), None);
    }

    #[test]
    fn a_binder_is_the_same_with_and_without_its_annotation() {
        assert!(DefFixture::names_binder("(def (limit i64) 3)", "limit"));
        assert!(!DefFixture::names_binder("(def (limit i64) 3)", "bound"));
    }
}
