use std::cell::RefCell;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, RustTemplate, TemplateEnd};
use crate::types::{PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct TemplateEnds<'p> {
    program: &'p TypedProgram,
    known: RefCell<FxHashMap<WrittenTemplate, TemplateEnd>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum WrittenTemplate {
    Named(BindingId),
    Inline(*const RustTemplate),
}

impl WrittenTemplate {
    fn of(expr: &TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => Some(Self::Named(*binding)),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                Some(Self::Inline(std::rc::Rc::as_ptr(template)))
            }
            _ => None,
        }
    }
}

impl<'p> TemplateEnds<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            known: RefCell::default(),
        }
    }

    pub fn stop_after(&self, expr: &TypedExpr) -> bool {
        self.program.templates.stops.are_possible() && self.after(expr) == TemplateEnd::Stops
    }

    pub fn after_the_last_of(&self, branch: &TypedExpr) -> TemplateEnd {
        match &branch.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => {
                (block.tail()).map_or(TemplateEnd::GoesOn, |tail| self.after_the_last_of(tail))
            }
            _ => self.after(branch),
        }
    }

    fn after(&self, expr: &TypedExpr) -> TemplateEnd {
        Self::evaluated(expr).map_or(TemplateEnd::GoesOn, |template| self.end_of(template))
    }

    fn evaluated(expr: &TypedExpr) -> Option<&TypedExpr> {
        match PassedCall::of(expr) {
            Some(call) => Some(call.callee),
            None => Some(expr).filter(|value| value.ty.parameters().is_none()),
        }
    }

    fn end_of(&self, template: &TypedExpr) -> TemplateEnd {
        let Some(written) = WrittenTemplate::of(template) else {
            return TemplateEnd::GoesOn;
        };
        if let Some(known) = self.known.borrow().get(&written) {
            return *known;
        }
        let templates = &self.program.templates.borrows;
        let end = templates.read_template(template, TemplateEnd::GoesOn, |parsed, _| {
            TemplateEnd::of(parsed)
        });
        self.known.borrow_mut().insert(written, end);
        end
    }
}
