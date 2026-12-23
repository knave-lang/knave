use rustc_hash::FxHashSet;

use super::loans::StoredParts;
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    Borrow, CopyRules, DefinitionTable, PassedCall, Pipelines, PositionTie, StoredLenders,
    TemplateTies, Type, TypedArgument, TypedBinder, TypedBlock, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct StructBorrows<'a> {
    program: &'a TypedProgram,
    parts: StoredParts<'a>,
    lenders: &'a StoredLenders,
    references: FxHashSet<BindingId>,
    holders: FxHashSet<BindingId>,
}

impl<'a> StructBorrows<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        lenders: &'a StoredLenders,
        parameter: BindingId,
    ) -> Self {
        Self {
            program,
            parts: StoredParts::new(program.declarations.types()),
            lenders,
            references: FxHashSet::from_iter([parameter]),
            holders: FxHashSet::from_iter([parameter]),
        }
    }

    pub(super) fn bind(&mut self, binder: &TypedBinder, bound: &TypedExpr) {
        if self.value(bound) {
            self.hold(binder);
            if !self.beneath(bound) {
                self.references.insert(binder.binding);
            }
        }
    }

    pub(super) fn hold(&mut self, binder: &TypedBinder) {
        if self.may_carry(&binder.ty) {
            self.holders.insert(binder.binding);
        }
    }

    pub(super) fn block(&self, block: &TypedBlock) -> bool {
        block.tail().is_some_and(|tail| self.value(tail))
    }

    pub(super) fn matched(&self, matched: &TypedExpr) -> bool {
        let copy = CopyRules::new(&self.program.declarations, &self.program.generics);
        self.value(matched) || (!copy.is_copy(&matched.ty) && self.place(matched))
    }

    pub(super) fn passed(&self, argument: &TypedArgument) -> bool {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.place(&argument.value),
            _ => self.value(&argument.value),
        }
    }

    pub(super) fn may_carry(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty)
            || Pipelines::new(self.program.declarations.types().rust_types()).may_hold_a_closure(ty)
    }

    fn value(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Fn(_) => self.captured_by(expr),
            _ => self.may_carry(&expr.ty) && self.carried_by(expr),
        }
    }

    fn carried_by(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.holders.contains(local),
            TypedExprKind::Borrow(_, place) => self.place(place),
            TypedExprKind::Deref(owner) => self.beneath(owner),
            TypedExprKind::Control(control) => {
                (control.tails().into_iter()).any(|tail| self.value(tail))
            }
            _ => self.carried_by_part(expr),
        }
    }

    fn carried_by_part(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.carried_by_field(expr, owner, label)
            }
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) => {
                self.beneath(base) || fields.iter().any(|(_, value)| self.value(value))
            }
            _ if let Some(call) = PassedCall::of(expr) => self.call(&call),
            _ => (expr.children().into_iter()).any(|child| self.value(child)),
        }
    }

    fn carried_by_field(&self, read: &TypedExpr, owner: &TypedExpr, label: &FieldLabel) -> bool {
        if self.borrows_field(read, owner, label) {
            self.storage_of(owner)
        } else {
            self.beneath(owner)
        }
    }

    fn borrows_field(&self, read: &TypedExpr, owner: &TypedExpr, label: &FieldLabel) -> bool {
        read.ty.is_reference() && !self.parts.are_shared_in(&owner.ty, label)
    }

    fn captured_by(&self, closure: &TypedExpr) -> bool {
        (self.holders.iter()).any(|holder| closure.mentions_local(*holder))
    }

    fn beneath(&self, owner: &TypedExpr) -> bool {
        match &owner.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.references.contains(local) => {
                false
            }
            TypedExprKind::Borrow(_, place) => self.value(place),
            TypedExprKind::Struct(TypedStructExpr::Field(outer, label))
                if self.borrows_field(owner, outer, label) =>
            {
                self.beneath(outer)
            }
            _ => self.value(owner),
        }
    }

    fn place(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.holders.contains(local),
            TypedExprKind::Deref(owner)
            | TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.storage_of(owner),
            _ => self.value(place),
        }
    }

    fn storage_of(&self, owner: &TypedExpr) -> bool {
        match owner.ty {
            Type::Ref(..) => self.value(owner),
            _ => self.place(owner),
        }
    }

    fn call(&self, call: &PassedCall<'_>) -> bool {
        if let TypedExprKind::Fn(repeated) = &call.callee.kind {
            return self.block(&repeated.body);
        }
        let ties = self.ties(call.callee);
        self.value(call.callee)
            || (call.arguments.iter().enumerate()).any(|(position, argument)| {
                match ties.tie_of(call.callee, position) {
                    Some(PositionTie::HeldBeneath) => self.passed_beneath(argument),
                    Some(_) => self.passed(argument),
                    None => false,
                }
            })
    }

    fn passed_beneath(&self, argument: &TypedArgument) -> bool {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.value(&argument.value),
            _ => self.beneath(&argument.value),
        }
    }

    fn ties(&self, callee: &TypedExpr) -> CalleeTies<'a> {
        CalleeTies {
            lenders: self.lenders,
            template: (self.program.template_borrows)
                .read_template(callee, None, |_, ties| ties.cloned()),
        }
    }
}

struct CalleeTies<'a> {
    lenders: &'a StoredLenders,
    template: Option<TemplateTies>,
}

impl CalleeTies<'_> {
    fn tie_of(&self, callee: &TypedExpr, position: usize) -> Option<PositionTie> {
        match &self.template {
            Some(ties) => ties.tie_at(position),
            None if (DefinitionTable::called_global(callee))
                .is_some_and(|function| self.lenders.include(function, position)) =>
            {
                Some(PositionTie::HeldBeneath)
            }
            None => Some(PositionTie::Lent),
        }
    }
}
