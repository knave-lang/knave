use rustc_hash::FxHashSet;

use super::borrow_sources::{BorrowSource, BorrowSources, CallbackInput};
use super::call_borrows::{BorrowingArgument, CallBorrows, InputBorrow};
use super::reference_layers::ReferenceLayers;
use crate::core::BindingId;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
    TypedStructExpr,
};

pub(super) struct DefinitionBorrows<'e> {
    pub sources: BorrowSources<'e>,
    pub calls: &'e CallBorrows<'e>,
    pub layers: ReferenceLayers<'e>,
    pub constants: PromotedConstants<'e>,
    pub shares_a_lifetime: bool,
    pub long_lived: FxHashSet<BindingId>,
}

impl DefinitionBorrows<'_> {
    pub(super) fn elided_parameters(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.sources
            .definition_parameters()
            .filter(|parameter| !self.long_lived.contains(parameter))
    }
}

pub(super) struct ShortBorrows<'s, 'e> {
    borrows: &'s DefinitionBorrows<'e>,
    tied: &'s FxHashSet<BindingId>,
    visited: FxHashSet<(BindingId, usize)>,
}

impl<'s, 'e> ShortBorrows<'s, 'e> {
    pub(super) fn new(borrows: &'s DefinitionBorrows<'e>, tied: &'s FxHashSet<BindingId>) -> Self {
        Self {
            borrows,
            tied,
            visited: FxHashSet::default(),
        }
    }

    pub(super) fn passed_as(mut self, argument: &'e TypedArgument, parameter: &Type) -> bool {
        self.argument(argument, parameter, 0)
    }

    pub(super) fn passed_to_callback(mut self, input: CallbackInput<'e>) -> bool {
        self.callback(input, 0)
    }

    fn argument(&mut self, argument: &'e TypedArgument, parameter: &Type, depth: usize) -> bool {
        let value = &argument.value;
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.borrowed(value, depth),
            _ => {
                let layers = value.ty.reference_depth();
                let removed = layers.saturating_sub(parameter.reference_depth());
                self.value(value, ReferenceLayers::beneath(depth, removed))
            }
        }
    }

    fn borrowed(&mut self, place: &'e TypedExpr, depth: usize) -> bool {
        (depth == 0 && self.place(place)) || self.value(place, depth.saturating_sub(1))
    }

    fn place(&mut self, place: &'e TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.local_place(*local, &place.ty),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lent_by_field_of(owner),
            TypedExprKind::Deref(reference) => self.value(reference, 0),
            _ => self.borrows.constants.dropped_temporary(place).is_some(),
        }
    }

    fn local_place(&mut self, local: BindingId, ty: &Type) -> bool {
        let lends_what_it_holds = !ty.is_reference()
            && (self.borrows.sources.type_of(local)).is_some_and(Type::is_reference);
        !lends_what_it_holds || self.local(local, 0)
    }

    fn lent_by_field_of(&mut self, owner: &'e TypedExpr) -> bool {
        if owner.ty.is_reference() {
            self.value(owner, 0)
        } else {
            self.place(owner)
        }
    }

    fn value(&mut self, value: &'e TypedExpr, depth: usize) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.local(*local, depth),
            TypedExprKind::Fn(function) => {
                (function.body.tail()).is_some_and(|tail| self.value(tail, depth))
            }
            _ => self.borrows.layers.hold_a_borrow(&value.ty, depth) && self.held(value, depth),
        }
    }

    fn held(&mut self, value: &'e TypedExpr, depth: usize) -> bool {
        match &value.kind {
            TypedExprKind::Borrow(_, place) => self.borrowed(place, depth),
            TypedExprKind::Deref(reference) => {
                self.value(reference, ReferenceLayers::beneath(depth, 1))
            }
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => self.field(value, depth),
            TypedExprKind::Control(control) => self.control(control, depth),
            _ => match PassedCall::of(value) {
                Some(call) => self.call(call, depth),
                None => (value.children().into_iter()).any(|child| self.value(child, depth)),
            },
        }
    }

    fn field(&mut self, read: &'e TypedExpr, depth: usize) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &read.kind else {
            return false;
        };
        let owned = !self
            .borrows
            .layers
            .field_keeps_type(&owner.ty, &label.name, &read.ty);
        let held = depth.saturating_sub(usize::from(owned));
        let within_owner = ReferenceLayers::beneath(held, owner.ty.reference_depth());
        (owned && depth == 0 && self.lent_by_field_of(owner)) || self.value(owner, within_owner)
    }

    fn control(&mut self, control: &'e TypedControl, depth: usize) -> bool {
        match control {
            TypedControl::Block(block) => {
                (block.tail()).is_some_and(|tail| self.value(tail, depth))
            }
            TypedControl::If(_, then, otherwise) => {
                self.value(then, depth) || self.value(otherwise, depth)
            }
            TypedControl::Match(matched) => (matched.arms.iter())
                .filter_map(|arm| arm.body.tail())
                .any(|tail| self.value(tail, depth)),
        }
    }

    fn call(&mut self, call: PassedCall<'e>, depth: usize) -> bool {
        match &call.callee.kind {
            TypedExprKind::Fn(repeated) => {
                (repeated.body.tail()).is_some_and(|tail| self.value(tail, depth))
            }
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) => self.local(*closure, depth),
            _ => {
                let borrowing = self.borrows.calls.held_by_result(call, depth);
                self.any_of(borrowing, call)
            }
        }
    }

    fn any_of(&mut self, borrowing: Vec<BorrowingArgument>, call: PassedCall<'e>) -> bool {
        borrowing
            .into_iter()
            .any(|BorrowingArgument { position, depth }| {
                (call.arguments.get(position))
                    .is_some_and(|argument| self.argument(argument, &argument.value.ty, depth))
            })
    }

    fn local(&mut self, local: BindingId, depth: usize) -> bool {
        let borrows = self.borrows;
        let holds_a_borrow = (borrows.sources.type_of(local))
            .is_some_and(|ty| borrows.layers.hold_a_borrow(ty, depth));
        holds_a_borrow
            && self.visited.insert((local, depth))
            && (borrows.sources.of(local).iter()).any(|source| self.source(local, *source, depth))
    }

    fn source(&mut self, local: BindingId, source: BorrowSource<'e>, depth: usize) -> bool {
        match source {
            BorrowSource::Definition => !self.borrows.long_lived.contains(&local),
            BorrowSource::Closure => self.closure_parameter(local),
            BorrowSource::AnyCaller => true,
            BorrowSource::Value(value) => self.bound_to(value, depth),
            BorrowSource::Argument(argument, parameter) => {
                self.argument(argument, parameter, depth)
            }
            BorrowSource::Callback(input) => self.callback(input, depth),
        }
    }

    fn closure_parameter(&self, local: BindingId) -> bool {
        self.tied.contains(&local) || !self.borrows.long_lived.contains(&local)
    }

    fn bound_to(&mut self, value: &'e TypedExpr, depth: usize) -> bool {
        self.value(value, depth)
            || (!self.borrows.layers.hold_a_borrow(&value.ty, 0) && self.place(value))
    }

    fn callback(&mut self, input: CallbackInput<'e>, depth: usize) -> bool {
        match self.borrows.calls.held_by_input(input, depth) {
            InputBorrow::OfTheCall => true,
            InputBorrow::Of(borrowing) => self.any_of(borrowing, input.call),
        }
    }
}
