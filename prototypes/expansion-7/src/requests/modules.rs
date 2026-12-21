use std::marker::PhantomData;

use super::{Request, TopLevelItem};
use crate::syntax::{Diagnostic, Form};

pub struct ModuleLoading<'n>(pub &'n str);

impl Request for ModuleLoading<'_> {
    type Answer<'a> = Result<(), Diagnostic>;
}

pub trait DeclaredDefinition<C> {
    fn lower(self: Box<Self>, context: &mut C)
    -> Result<(String, crate::syntax::Expr), Diagnostic>;
}

pub struct DefinitionDeclaring<'f, C> {
    pub form: &'f Form,
    context: PhantomData<fn(&mut C)>,
}

impl<'f, C> DefinitionDeclaring<'f, C> {
    pub fn of(form: &'f Form) -> Self {
        Self {
            form,
            context: PhantomData,
        }
    }
}

impl<C> Request for DefinitionDeclaring<'_, C> {
    type Answer<'a> = Result<TopLevelItem<C>, Diagnostic>;
}
