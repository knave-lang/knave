use super::word_clause::WordClause;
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
            match Self::word(form, name) {
                Some(word) => clauses.written.push(WordClause { form, word }),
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

    fn word(clause: &'f Form, name: &str) -> Option<&'f str> {
        let [head, word] = clause.as_list()? else {
            return None;
        };
        let head = head.as_symbol()?;
        (head.name() == name).then_some(word.as_symbol()?.name())
    }
}
