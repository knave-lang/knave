use rustc_hash::FxHashSet;

use super::assemblies::Assemblies;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedExprKind};

#[derive(Clone)]
pub(super) struct UntypedLocals<'a> {
    assemblies: Assemblies<'a>,
    locals: FxHashSet<BindingId>,
}

impl<'a> UntypedLocals<'a> {
    pub(super) fn new(assemblies: Assemblies<'a>) -> Self {
        Self {
            assemblies,
            locals: FxHashSet::default(),
        }
    }

    pub(super) fn bind(&mut self, local: BindingId, value: &TypedExpr) {
        if self.is_empty_holder(value) {
            self.locals.insert(local);
        }
    }

    pub(super) fn settle(&mut self, local: BindingId) {
        self.locals.remove(&local);
    }

    pub(super) fn reach_template_call<'e>(
        &self,
        value: &TypedExpr,
        mut passed: impl Iterator<Item = &'e TypedExpr>,
    ) -> bool {
        self.is_template_call(value)
            && passed
                .any(|part| Self::root_of(part).is_some_and(|local| self.locals.contains(&local)))
    }

    pub(super) fn settle_passed<'e>(
        &mut self,
        value: &TypedExpr,
        passed: impl Iterator<Item = &'e TypedExpr> + Clone,
    ) {
        let leaves_untyped = self.is_template_call(value)
            && !value.ty.holds_function()
            && !(passed.clone()).any(|part| part.ty.holds_function() && self.gives_type(part));
        if !leaves_untyped {
            for local in passed.filter_map(Self::root_of) {
                self.settle(local);
            }
        }
    }

    pub(super) fn gives_type(&self, part: &TypedExpr) -> bool {
        match Self::root_of(part) {
            Some(local) => !self.locals.contains(&local),
            None => !self.is_empty_holder(part),
        }
    }

    pub(super) fn root_of(part: &TypedExpr) -> Option<BindingId> {
        match &part.kind {
            TypedExprKind::Borrow(_, borrowed) => Self::root_of(borrowed),
            _ => part.place_root(),
        }
    }

    fn is_empty_holder(&self, value: &TypedExpr) -> bool {
        self.assemblies.of(value).is_some_and(|assembly| {
            !assembly.result.holds_function()
                && (assembly.parts.iter())
                    .all(|(_, part)| !part.ty.holds_function() || self.is_empty_holder(part))
        })
    }

    fn is_template_call(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            (self.assemblies.program().templates.borrows).is_template(call.callee)
        })
    }
}
