use crate::core::{DefinitionForm, KernelForm};
use crate::expand::shape::DefParts;
use crate::reader::Form;

#[derive(Clone, Default)]
pub(in crate::expand) struct RejectedDefinitions {
    names: Option<Vec<Form>>,
}

impl RejectedDefinitions {
    pub(in crate::expand) fn open(&mut self) -> Option<Vec<Form>> {
        self.names.replace(Vec::new())
    }

    pub(in crate::expand) fn close(&mut self, enclosing: Option<Vec<Form>>) -> Vec<Form> {
        std::mem::replace(&mut self.names, enclosing)
            .expect("a body item closes the rejections it opens")
    }

    pub(in crate::expand) fn record_rejected(&mut self, kernel: KernelForm, form: &Form) {
        let parts = DefParts::of(form);
        if let (KernelForm::Definition(DefinitionForm::Def), Some(names), Some(parts)) =
            (kernel, self.names.as_mut(), parts)
            && !names.iter().any(|name| parts.names_binder(name))
        {
            names.push(parts.binder.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RejectedDefinitions;
    use crate::core::{DefinitionForm, KernelForm};
    use crate::reader::{Form, Reader};
    use crate::source::SourceMap;

    struct RejectionFixture {
        rejected: RejectedDefinitions,
    }

    impl RejectionFixture {
        const DEF: KernelForm = KernelForm::Definition(DefinitionForm::Def);

        fn open() -> Self {
            let mut rejected = RejectedDefinitions::default();
            rejected.open();
            Self { rejected }
        }

        fn reject(&mut self, kernel: KernelForm, text: &str) {
            let mut sources = SourceMap::default();
            let source = sources.add("rejected", text);
            let forms = Reader::new(sources.file(source)).read();
            let forms = forms.unwrap_or_else(|_| panic!("`{text}` reads"));
            self.rejected.record_rejected(kernel, &forms[0]);
        }

        fn close(&mut self, enclosing: Option<Vec<Form>>) -> Vec<String> {
            let names = self.rejected.close(enclosing);
            names.iter().map(Form::to_string).collect()
        }
    }

    #[test]
    fn a_rejected_name_is_kept_once() {
        let mut fixture = RejectionFixture::open();
        fixture.reject(RejectionFixture::DEF, "(def limit 3)");
        fixture.reject(RejectionFixture::DEF, "(def (limit i64) 4)");
        fixture.reject(RejectionFixture::DEF, "(def bound 5)");
        assert_eq!(fixture.close(None), ["limit", "bound"]);
    }

    #[test]
    fn only_a_def_that_names_a_binder_is_kept() {
        let mut fixture = RejectionFixture::open();
        fixture.reject(KernelForm::Local, "(local limit 3)");
        fixture.reject(RejectionFixture::DEF, "(def)");
        assert!(fixture.close(None).is_empty());
    }

    #[test]
    fn a_rejection_outside_every_body_item_is_not_kept() {
        let mut fixture = RejectionFixture {
            rejected: RejectedDefinitions::default(),
        };
        fixture.reject(RejectionFixture::DEF, "(def limit 3)");
        assert!(fixture.rejected.open().is_none());
    }

    #[test]
    fn an_inner_body_item_leaves_the_names_of_the_enclosing_one() {
        let mut fixture = RejectionFixture::open();
        fixture.reject(RejectionFixture::DEF, "(def outer 3)");
        let enclosing = fixture.rejected.open();
        fixture.reject(RejectionFixture::DEF, "(def inner 4)");
        assert_eq!(fixture.close(enclosing), ["inner"]);
        assert_eq!(fixture.close(None), ["outer"]);
    }
}
