mod rewrite_search;
pub mod rewritten_functions;
pub mod site;
pub mod sites;
pub mod text_definitions;

use std::cell::OnceCell;
use std::rc::Rc;

use super::text_names::TextNames;
use super::text_program::rewritten_functions::RewrittenFunctions;
use super::text_program::sites::Sites;
use super::text_program::text_definitions::TextDefinitions;
use super::text_traits::TextTraits;
use super::text_types::TextTypes;
use super::written_bindings::WrittenBindings;
use crate::types::TypedProgram;

pub struct TextProgram<'p> {
    program: &'p TypedProgram,
    definitions: TextDefinitions<'p>,
    written: WrittenBindings,
    sites: OnceCell<Rc<Sites>>,
}

impl<'p> TextProgram<'p> {
    pub fn of(program: &'p TypedProgram, functions: Rc<RewrittenFunctions>) -> Self {
        Self {
            program,
            definitions: TextDefinitions::of(program, functions),
            written: WrittenBindings::of(program),
            sites: OnceCell::new(),
        }
    }

    pub fn definitions(&self) -> &TextDefinitions<'p> {
        &self.definitions
    }

    pub fn sites(&self) -> &Rc<Sites> {
        self.sites
            .get_or_init(|| Rc::new(Sites::of(self.definitions.rewritten())))
    }

    pub fn written(&self) -> &WrittenBindings {
        &self.written
    }

    pub fn traits(&self) -> TextTraits<'p> {
        TextTraits::new(self.program.declarations.traits().table())
    }

    pub fn names(&self) -> TextNames<'p> {
        TextNames::new(self.program)
    }

    pub fn types(&self) -> TextTypes<'p> {
        TextTypes::new(self.program)
    }
}
