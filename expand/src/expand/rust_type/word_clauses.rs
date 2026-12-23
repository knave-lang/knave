use crate::reader::Form;

pub(super) struct WordClauses<'f> {
    pub(super) written: Vec<WordClause<'f>>,
    pub(super) kept: Vec<Form>,
}

pub(super) struct WordClause<'f> {
    pub(super) form: &'f Form,
    pub(super) word: &'f str,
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

    fn word(clause: &'f Form, name: &str) -> Option<&'f str> {
        let [head, word] = clause.as_list()? else {
            return None;
        };
        let head = head.as_symbol()?;
        (head.name() == name).then_some(word.as_symbol()?.name())
    }
}
