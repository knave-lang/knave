use std::cell::RefCell;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, RustTemplate, TemplateEnd};
use crate::ownership::loans::destructors::DestructorReads;
use crate::ownership::regions::UserRust;
use crate::types::{
    PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, ValuelessTypes,
};

pub struct TemplateEnds<'p> {
    program: &'p TypedProgram,
    user_rust: UserRust<'p>,
    valueless: RefCell<FxHashMap<Type, bool>>,
    can_stop: bool,
    can_raise_a_doubt: bool,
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
    pub fn new(program: &'p TypedProgram, reads: &DestructorReads<'p>) -> Self {
        Self {
            program,
            user_rust: UserRust::of(program),
            valueless: RefCell::default(),
            can_stop: program.templates.stops.are_possible(),
            can_raise_a_doubt: reads.can_happen(),
            known: RefCell::default(),
        }
    }

    pub fn after(&self, expr: &TypedExpr) -> TemplateEnd {
        if !self.can_stop && !self.can_raise_a_doubt {
            return TemplateEnd::GoesOn;
        }
        let end =
            Self::evaluated(expr).map_or(TemplateEnd::GoesOn, |template| self.end_of(template));
        if self.can_raise_a_doubt && self.may_give_no_value(expr) {
            end.max(TemplateEnd::Unknown)
        } else {
            end
        }
    }

    fn may_give_no_value(&self, expr: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some()
            && matches!(expr.ty, Type::Named(..))
            && self.is_valueless(&expr.ty)
    }

    fn is_valueless(&self, ty: &Type) -> bool {
        if let Some(known) = self.valueless.borrow().get(ty) {
            return *known;
        }
        let is_valueless = ValuelessTypes::new(self.program).is_valueless(ty);
        (self.valueless.borrow_mut()).insert(ty.clone(), is_valueless);
        is_valueless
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
        let end = self.read(template);
        self.known.borrow_mut().insert(written, end);
        end
    }

    fn read(&self, template: &TypedExpr) -> TemplateEnd {
        let templates = &self.program.templates.borrows;
        let end = templates.read_template(template, TemplateEnd::Unknown, |parsed, _| {
            TemplateEnd::of(parsed)
        });
        if end == TemplateEnd::Unknown && !self.user_rust.implements(template) {
            TemplateEnd::GoesOn
        } else {
            end
        }
    }
}
