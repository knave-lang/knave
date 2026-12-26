use crate::reader::{Form, Symbol};

pub(in crate::expand) struct WordClause<'f> {
    pub(in crate::expand) form: &'f Form,
    pub(in crate::expand) head: &'f Symbol,
    pub(in crate::expand) word: &'f str,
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
}
