use std::collections::VecDeque;

use crate::requests::{DefinitionDeclaring, Handled, TopLevelItem};
use crate::syntax::{Diagnostic, Expr, Form};

pub struct ModuleBody {
    forms: Vec<Form>,
}

impl ModuleBody {
    pub fn new(forms: Vec<Form>) -> Self {
        Self { forms }
    }

    pub fn expand<C>(self, context: &mut C) -> Result<Vec<(String, Expr)>, Diagnostic>
    where
        for<'f> DefinitionDeclaring<'f, C>: Handled<C>,
    {
        let mut declared = Vec::new();
        let mut pending: VecDeque<Form> = self.forms.into();
        while let Some(form) = pending.pop_front() {
            match DefinitionDeclaring::of(&form).handle(context)? {
                TopLevelItem::Declared(definition) => declared.push(definition),
                TopLevelItem::Spliced(items) => items
                    .into_iter()
                    .rev()
                    .for_each(|item| pending.push_front(item)),
                TopLevelItem::NotADefinition => {
                    return Err(Diagnostic(format!("{form:?} is not a definition")));
                }
            }
        }
        declared
            .into_iter()
            .map(|definition| definition.lower(context))
            .collect()
    }
}
