use super::lent_clause_problems::LentClauseProblems;
use crate::core::RustTemplate;
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::shape::Shape;
use crate::reader::{Form, Symbol};

pub(super) struct LentClause {
    pub(super) view: Form,
    pub(super) text: Form,
}

impl LentClause {
    pub(super) fn take_from(
        items: &mut Vec<Form>,
        shape: &Shape<'_>,
    ) -> Result<Option<Self>, Diagnostic> {
        let Some((position, clause)) = Self::first_in(items) else {
            return Ok(None);
        };
        items.remove(position);
        match Self::first_in(items) {
            Some((repeated, _)) => Err(LentClauseProblems::repeated(shape, &items[repeated])),
            None => Ok(Some(clause)),
        }
    }

    fn first_in(items: &[Form]) -> Option<(usize, Self)> {
        (items.iter().enumerate())
            .skip(Expander::RUST_PARTS)
            .find_map(|(position, form)| Some((position, Self::read(form)?)))
    }

    fn read(form: &Form) -> Option<Self> {
        let [head, view, text] = form.as_list()? else {
            return None;
        };
        let is_lent = head.as_symbol().map(Symbol::name) == Some(RustTemplate::LENT_CLAUSE);
        is_lent.then(|| Self {
            view: view.clone(),
            text: text.clone(),
        })
    }
}
