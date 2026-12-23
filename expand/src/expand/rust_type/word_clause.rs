use crate::reader::Form;

pub(super) struct WordClause<'f> {
    pub(super) form: &'f Form,
    pub(super) word: &'f str,
}
