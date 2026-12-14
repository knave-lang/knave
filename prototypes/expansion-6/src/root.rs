use std::marker::PhantomData;

use crate::expansion::Expansion;
use crate::expression::WhereType;
use crate::interpret::MacroCode;
use crate::requests::{Handled, ModuleLoading, TypeLowering};
use crate::state::bindings::Binding;
use crate::state::modules::SourceMap;
use crate::syntax::{Diagnostic, Expr, Form, Program};

pub struct Expander<'s, E = Expansion<'s>> {
    expansion: E,
    sources: PhantomData<&'s mut SourceMap>,
}

impl<'s> Expander<'s> {
    pub fn new(sources: &'s mut SourceMap) -> Self {
        Self {
            expansion: Expansion::new(sources),
            sources: PhantomData,
        }
    }

    pub fn with_macro(mut self, name: &str, code: MacroCode) -> Self {
        Expander::over(&mut self.expansion).define_macro(name, code);
        self
    }

    pub fn expand(mut self, module: &str) -> Result<Program, Vec<Diagnostic>> {
        let loaded = ModuleLoading(module).handle(&mut self.expansion);
        let mut problems = self.expansion.reports.problems.take();
        problems.extend(loaded.err());
        if !problems.is_empty() {
            return Err(problems);
        }
        Ok(Program {
            definitions: self.expansion.modules.registry.take_definitions(),
        })
    }

    pub fn warnings(&mut self) -> Vec<Diagnostic> {
        self.expansion.reports.problems.take()
    }
}

impl<'e, 's> Expander<'s, &'e mut Expansion<'s>> {
    fn over(expansion: &'e mut Expansion<'s>) -> Self {
        Self {
            expansion,
            sources: PhantomData,
        }
    }

    fn define_macro(&mut self, name: &str, code: MacroCode) {
        self.expansion.macros.table.define(name, code);
        self.expansion
            .bindings
            .table
            .define(name, Binding::Macro(name.to_string()));
    }

    fn lower_type(&mut self, form: &Form) -> Result<Expr, Diagnostic> {
        let [_, condition] = form.items() else {
            return Err(Diagnostic("where takes one condition".to_string()));
        };
        WhereType::new(condition).lower(&mut *self.expansion)
    }
}

impl<'s> Handled<Expansion<'s>> for TypeLowering<'_> {
    fn handle(self, expansion: &mut Expansion<'s>) -> Result<Expr, Diagnostic> {
        Expander::over(expansion).lower_type(self.0)
    }
}
