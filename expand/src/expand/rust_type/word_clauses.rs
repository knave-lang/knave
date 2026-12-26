use crate::expand::rust_form::WordClause;
use crate::reader::Form;

pub(super) struct WordClauses<'f> {
    written: Vec<WordClause<'f>>,
    kept: Vec<Form>,
}

impl<'f> WordClauses<'f> {
    pub(super) fn read(items: &'f [Form], name: &str, fixed_parts: usize) -> Self {
        let (fixed, stated) = items.split_at(fixed_parts.min(items.len()));
        let mut clauses = Self {
            written: Vec::new(),
            kept: fixed.to_vec(),
        };
        for form in stated {
            match WordClause::read(form, name) {
                Some(clause) => clauses.written.push(clause),
                None => clauses.kept.push(form.clone()),
            }
        }
        clauses
    }

    pub(super) fn written(&self) -> &[WordClause<'f>] {
        &self.written
    }

    pub(super) fn into_kept(self) -> Vec<Form> {
        self.kept
    }
}
