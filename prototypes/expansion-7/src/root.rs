use std::marker::PhantomData;

use crate::expansion::Expansion;
use crate::expression::WhereType;
use crate::interpret::MacroCode;
use crate::requests::{Handled, ModuleLoading, Source, TypeLowering};
use crate::state::bindings::{Binding, BindingTable};
use crate::state::macros::MacroTable;
use crate::state::modules::SourceMap;
use crate::state::reports::ProblemReport;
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
        let mut groups = self.expansion.into_groups();
        let mut problems = groups.reports.problems.take();
        problems.extend(loaded.err());
        if !problems.is_empty() {
            return Err(problems);
        }
        Ok(Program {
            definitions: groups.modules.registry.take_definitions(),
        })
    }

    pub fn warnings(&mut self) -> Vec<Diagnostic> {
        Source::<ProblemReport>::new()
            .handle(&mut self.expansion)
            .take()
    }

    pub fn defines(&self, name: &str) -> bool {
        self.expansion
            .reading()
            .bindings
            .table
            .resolve(name)
            .is_some()
    }
}

impl<'e, 's> Expander<'s, &'e mut Expansion<'s>> {
    pub(crate) fn over(expansion: &'e mut Expansion<'s>) -> Self {
        Self {
            expansion,
            sources: PhantomData,
        }
    }

    fn define_macro(&mut self, name: &str, code: MacroCode) {
        Source::<MacroTable>::new()
            .handle(self.expansion)
            .define(name, code);
        Source::<BindingTable>::new()
            .handle(self.expansion)
            .define(name, Binding::Macro(name.to_string()));
    }

    pub(crate) fn lower_type(&mut self, form: &Form) -> Result<Expr, Diagnostic> {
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
