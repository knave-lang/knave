use rustc_hash::{FxHashMap, FxHashSet};

use super::matched_part::MatchedPart;
use super::parameter_ties::ParameterTies;
use super::stored_arguments::{Store, StoredArguments};
use crate::core::BindingId;
use crate::ownership::borrowed_fields::BorrowedFields;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedProgram, TypedStructExpr,
};

pub(super) struct ReferenceFlows<'r> {
    program: &'r TypedProgram,
    ties: &'r dyn ParameterTies,
    parameters: &'r FxHashSet<BindingId>,
    owners: FxHashMap<BindingId, Type>,
    held: FxHashMap<BindingId, FxHashSet<BindingId>>,
    stored: FxHashSet<BindingId>,
}

impl<'r> ReferenceFlows<'r> {
    pub(super) fn out_of(
        ties: &'r dyn ParameterTies,
        parameters: &'r FxHashSet<BindingId>,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        let mut flows = Self {
            program: ties.program(),
            ties,
            parameters,
            owners: FxHashMap::default(),
            held: FxHashMap::default(),
            stored: FxHashSet::default(),
        };
        while flows.grow_from(&lambda.body) {}
        let mut lent = (lambda.body.tail()).map_or_else(FxHashSet::default, |tail| flows.of(tail));
        lent.extend(flows.stored);
        lent
    }

    fn grow_from(&mut self, body: &TypedBlock) -> bool {
        let known = self.size();
        self.visit_block(body);
        self.size() > known
    }

    fn size(&self) -> usize {
        self.stored.len() + self.held.values().map(FxHashSet::len).sum::<usize>()
    }

    fn visit_block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.visit(value);
                    let references = self.of(value);
                    self.hold(binder.binding, references);
                }
                TypedBodyItem::Expr(expr) => self.visit(expr),
            }
        }
    }

    fn visit(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.visit_block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.visit_match(matched),
            _ => {
                if let Some(call) = PassedCall::of(expr) {
                    self.store_arguments(call);
                }
                for child in expr.children() {
                    self.visit(child);
                }
            }
        }
    }

    fn visit_match(&mut self, matched: &TypedMatch) {
        self.visit(&matched.value);
        let references = self.of(&matched.value);
        let matches_a_parameter = self.is_part_of_a_parameter(&matched.value);
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                self.hold(binder.binding, references.clone());
                if matches_a_parameter {
                    self.owners.insert(binder.binding, matched.value.ty.clone());
                }
            }
            self.visit_block(&arm.body);
        }
    }

    fn store_arguments(&mut self, call: PassedCall<'_>) {
        for Store { target, value } in self.stores_of(call) {
            let references = self.passed(&call.arguments[value]);
            match call.arguments[target].value.place_root() {
                Some(root) if !self.parameters.contains(&root) => self.hold(root, references),
                _ => self.stored.extend(references),
            }
        }
    }

    fn stores_of(&self, call: PassedCall<'_>) -> Vec<Store> {
        match call.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) if self.ties.know(function) => {
                self.ties.stores_of(function)
            }
            _ => StoredArguments::of(&call.callee.ty).stores(self.program),
        }
    }

    fn hold(&mut self, binding: BindingId, references: FxHashSet<BindingId>) {
        if !references.is_empty() {
            self.held.entry(binding).or_default().extend(references);
        }
    }

    fn of(&self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        if !self.program.type_holds_borrow(&expr.ty) && !expr.ty.is_held_as_view() {
            return FxHashSet::default();
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.read(*binding, &expr.ty),
            TypedExprKind::Deref(place) => self.copied(place),
            TypedExprKind::Borrow(_, place) => self.borrowed(place),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.field(expr, owner),
            TypedExprKind::Control(control) => {
                let tails = control.tails().into_iter();
                tails.flat_map(|tail| self.of(tail)).collect()
            }
            _ => match PassedCall::of(expr) {
                Some(call) => self.call(call),
                None => self.children(expr),
            },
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
        self.held.get(&binding).cloned().unwrap_or_default()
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
        let mut references = self.of(call.callee);
        for (position, argument) in call.arguments.iter().enumerate() {
            if self.may_return(call.callee, position) {
                references.extend(self.passed(argument));
            }
        }
        references
    }

    fn may_return(&self, callee: &TypedExpr, position: usize) -> bool {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) if self.ties.know(function) => {
                self.ties.may_return(function, position)
            }
            _ => true,
        }
    }

    fn passed(&self, argument: &TypedArgument) -> FxHashSet<BindingId> {
        let value = &argument.value;
        match argument.borrow {
            Borrow::Deref(_) | Borrow::Collapse(_) => self.copied(value),
            Borrow::Shared | Borrow::Mutable | Borrow::Reborrow => self.borrowed(value),
            Borrow::None | Borrow::Passthrough | Borrow::Pending(_) => self.of(value),
        }
    }

    fn children(&self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        expr.children()
            .into_iter()
            .flat_map(|child| self.of(child))
            .collect()
    }
}
