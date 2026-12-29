use std::rc::Rc;

use super::call_sites::CallSites;
use super::global::Global;
use super::linked_leaf::LinkedLeaf;
use super::links::Links;
use super::template_linker::TemplateLinker;
use crate::core::{BindingId, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::run::problems::{RunProblems, UninterpretedForm};
use crate::types::{ImplSelection, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct DefinitionLinker<'l, 'p> {
    program: &'p TypedProgram,
    links: &'l mut Links<'p>,
    sites: CallSites,
}

impl<'l, 'p> DefinitionLinker<'l, 'p> {
    pub fn new(program: &'p TypedProgram, links: &'l mut Links<'p>, sites: CallSites) -> Self {
        Self {
            program,
            links,
            sites,
        }
    }

    pub fn link(&mut self, expr: &TypedExpr) -> Result<Option<LinkedLeaf>, Diagnostic> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, selected)) => {
                self.global((*binding, *selected), expr).map(Some)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                self.template(template, expr).map(Some)
            }
            _ => Ok(None),
        }
    }

    fn global(
        &mut self,
        (binding, selected): (BindingId, Option<ImplSelection>),
        expr: &TypedExpr,
    ) -> Result<LinkedLeaf, Diagnostic> {
        let reached_from = self.sites.reported(expr.span);
        let definition = match selected {
            Some(_) => None,
            None => self.links.global(binding, reached_from),
        };
        match definition {
            Some(Global::Function(function)) => Ok(LinkedLeaf::Function(function)),
            Some(Global::Constant(constant)) => Ok(LinkedLeaf::Constant(constant)),
            Some(Global::Template(template)) => self.template(&template, expr),
            None => Err(RunProblems::uninterpreted(
                UninterpretedForm::TRAIT_CALL,
                reached_from,
            )),
        }
    }

    fn template(
        &self,
        template: &Rc<RustTemplate>,
        expr: &TypedExpr,
    ) -> Result<LinkedLeaf, Diagnostic> {
        TemplateLinker::new(self.program, self.sites).link(template, &expr.ty, expr.span)
    }
}
