use crate::reader::{Form, Symbol};
use crate::source::Span;

pub(in crate::expand) struct WordClause<'f> {
    form: &'f Form,
    head: &'f Symbol,
    word: &'f str,
}

impl<'f> WordClause<'f> {
    pub(in crate::expand) fn read(form: &'f Form, name: &str) -> Option<Self> {
        let [head, word] = form.as_list()? else {
            return None;
        };
        let head = head.as_symbol().filter(|head| head.name() == name)?;
        let word = word.as_symbol()?.name();
        Some(Self { form, head, word })
    }

    pub(in crate::expand) fn span(&self) -> Span {
        self.form.span()
    }

    pub(in crate::expand) fn form(&self) -> &'f Form {
        self.form
    }

    pub(in crate::expand) fn head(&self) -> &'f Symbol {
        self.head
    }

    pub(in crate::expand) fn word(&self) -> &'f str {
        self.word
    }
}
