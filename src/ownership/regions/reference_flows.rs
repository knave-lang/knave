use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_values::BoundValues;
use super::callee_ties::CalleeTies;
use super::held_references::HeldReferences;
use super::matched_part::MatchedPart;
use super::parameter_ties::ParameterTies;
use super::stored_arguments::Store;
use crate::core::BindingId;
use crate::ownership::borrowed_fields::BorrowedFields;
use crate::types::{
    Borrow, PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
    TypedProgram, TypedStructExpr,
};

pub(super) struct ReferenceFlows<'r> {
    program: &'r TypedProgram,
    ties: &'r dyn ParameterTies,
    parameters: &'r FxHashSet<BindingId>,
    owners: FxHashMap<BindingId, Type>,
    held: HeldReferences,
    bound: BoundValues,
}

impl<'r> ReferenceFlows<'r> {
    pub(super) fn new(ties: &'r dyn ParameterTies, parameters: &'r FxHashSet<BindingId>) -> Self {
        Self {
            program: ties.program(),
            ties,
            parameters,
            owners: FxHashMap::default(),
            held: HeldReferences::default(),
            bound: BoundValues::default(),
        }
    }

    pub(super) fn count(&self) -> usize {
        self.held.count()
    }

    pub(super) fn leaving(self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        let mut leaving = self.returned_by(lambda);
        leaving.extend(self.held.into_leaving());
        leaving
    }

    pub(super) fn bind(&mut self, local: BindingId, value: &TypedExpr) {
        self.bound.bind(local, value);
        self.receive(local, value);
    }

    pub(super) fn receive(&mut self, local: BindingId, value: &TypedExpr) {
        self.held.hold(local, self.of(value));
    }

    pub(super) fn bind_parts(&mut self, matched: &TypedMatch) {
        let references = self.of(&matched.value);
        let matches_a_parameter = self.is_part_of_a_parameter(&matched.value);
        for binder in (matched.arms.iter()).flat_map(|arm| arm.pattern.binders()) {
            self.held.hold(binder.binding, references.clone());
            if matches_a_parameter {
                self.owners.insert(binder.binding, matched.value.ty.clone());
            }
        }
    }

    fn returned_by(&self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        (lambda.body.tail()).map_or_else(FxHashSet::default, |tail| self.of(tail))
    }

    pub(super) fn store_arguments(&mut self, call: PassedCall<'_>) {
        for Store { target, value } in self.callee_ties(call).stores() {
            let references = self.passed(call, value);
            match call.arguments[target].value.place_root() {
                Some(root) if !self.parameters.contains(&root) => self.held.hold(root, references),
                _ => self.held.let_leave(references),
            }
        }
    }

    fn of(&self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        if !self.program.type_holds_borrow(&expr.ty) {
            return FxHashSet::default();
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.read(*binding, &expr.ty),
            TypedExprKind::Deref(place) => self.copied(place),
            TypedExprKind::Borrow(_, place) => self.borrowed(place),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.field(expr, owner),
            TypedExprKind::Fn(_) => self.captured(expr),
            _ => self.computed(expr),
        }
    }

    fn captured(&self, closure: &TypedExpr) -> FxHashSet<BindingId> {
        (self.parameters.iter().copied())
            .chain(self.held.holders())
            .filter(|local| closure.mentions_local(*local))
            .flat_map(|local| self.local(local))
            .collect()
    }

    fn computed(&self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        if let TypedExprKind::Control(control) = &expr.kind {
            let tails = control.tails().into_iter();
            return tails.flat_map(|tail| self.of(tail)).collect();
        }
        match PassedCall::of(expr) {
            Some(call) => self.call(call),
            None => (expr.children().into_iter())
                .flat_map(|child| self.of(child))
                .collect(),
        }
    }

    fn read(&self, binding: BindingId, read: &Type) -> FxHashSet<BindingId> {
        match self.owners.get(&binding) {
            Some(owner) if !MatchedPart::new(read, owner).may_lend_its_owner() => {
                FxHashSet::default()
            }
            _ => self.local(binding),
        }
    }

    fn local(&self, binding: BindingId) -> FxHashSet<BindingId> {
        if self.parameters.contains(&binding) {
            return FxHashSet::from_iter([binding]);
        }
        self.held.held_by(binding)
    }

    fn copied(&self, place: &TypedExpr) -> FxHashSet<BindingId> {
        if self.is_part_of_a_parameter(place) {
            FxHashSet::default()
        } else {
            self.of(place)
        }
    }

    fn borrowed(&self, place: &TypedExpr) -> FxHashSet<BindingId> {
        match (&place.kind, place.place_root()) {
            (TypedExprKind::Deref(reference), _) => self.of(reference),
            (_, Some(root)) => self.local(root),
            _ => self.of(place),
        }
    }

    fn field(&self, read: &TypedExpr, owner: &TypedExpr) -> FxHashSet<BindingId> {
        let types = self.program.declarations.types();
        if BorrowedFields::new(types).lends(read) {
            self.borrowed(owner)
        } else {
            self.copied(owner)
        }
    }

    fn is_part_of_a_parameter(&self, place: &TypedExpr) -> bool {
        (place.place_root())
            .is_some_and(|root| self.parameters.contains(&root) || self.owners.contains_key(&root))
    }

    fn call(&self, call: PassedCall<'_>) -> FxHashSet<BindingId> {
        let ties = self.callee_ties(call);
        let mut references = match &self.bound.behind(call.callee).kind {
            TypedExprKind::Fn(lambda) => self.returned_by(lambda),
            _ => self.of(call.callee),
        };
        for position in 0..call.arguments.len() {
            if ties.may_return(position) {
                references.extend(self.passed(call, position));
            }
        }
        references
    }

    fn callee_ties<'c>(&'c self, call: PassedCall<'c>) -> CalleeTies<'c> {
        CalleeTies::of(self.ties, call.callee)
    }

    fn passed(&self, call: PassedCall<'_>, position: usize) -> FxHashSet<BindingId> {
        let argument = &call.arguments[position];
        let ties = self.callee_ties(call);
        if ties.lends_content_alone(position) {
            let layers = ties.layers_taken_off(position, &argument.value.ty);
            return self.beneath(layers, &argument.value);
        }
        match argument.borrow {
            Borrow::Deref(_) | Borrow::Collapse(_) => self.copied(&argument.value),
            Borrow::Shared | Borrow::Mutable | Borrow::Reborrow => self.borrowed(&argument.value),
            Borrow::None | Borrow::Passthrough | Borrow::Pending(_) => self.of(&argument.value),
        }
    }

    fn beneath(&self, layers: usize, value: &TypedExpr) -> FxHashSet<BindingId> {
        if !value.ty.is_reference() {
            return self.copied(value);
        }
        let Some(deeper) = layers.checked_sub(1) else {
            return self.of(value);
        };
        match &self.bound.behind(value).kind {
            TypedExprKind::Borrow(_, place) if value.ty.referent().is_reference() => {
                self.beneath(deeper, place)
            }
            TypedExprKind::Borrow(_, place) => self.copied(place),
            _ => self.copied(value),
        }
    }
}
