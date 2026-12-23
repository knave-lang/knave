use rustc_hash::FxHashSet;

use super::borrow_sources::BorrowSource;
use super::call_borrows::{BorrowingArgument, InputBorrow};
use super::callback_input::CallbackInput;
use super::definition_borrows::DefinitionBorrows;
use super::local_verdicts::LocalVerdicts;
use super::sought_borrow::SoughtBorrow;
use crate::core::BindingId;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub(super) struct ShortBorrows<'s, 'e> {
    borrows: &'s DefinitionBorrows<'e>,
    tied: &'s FxHashSet<BindingId>,
    locals: LocalVerdicts,
}

impl<'s, 'e> ShortBorrows<'s, 'e> {
    pub(super) fn new(borrows: &'s DefinitionBorrows<'e>, tied: &'s FxHashSet<BindingId>) -> Self {
        Self {
            borrows,
            tied,
            locals: LocalVerdicts::default(),
        }
    }

    pub(super) fn passed_as(mut self, argument: &'e TypedArgument, parameter: &Type) -> bool {
        let sought = SoughtBorrow::received_as(parameter, self.borrows.layers);
        self.argument(argument, parameter, sought)
    }

    pub(super) fn passed_to_callback(mut self, input: CallbackInput<'e>, parameter: &Type) -> bool {
        let sought = SoughtBorrow::received_as(parameter, self.borrows.layers);
        self.callback(input, sought)
    }

    fn argument(
        &mut self,
        argument: &'e TypedArgument,
        parameter: &Type,
        sought: SoughtBorrow,
    ) -> bool {
        let value = &argument.value;
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.borrowed(value, sought),
            _ => {
                let layers = value.ty.reference_depth();
                let removed = layers.saturating_sub(parameter.reference_depth());
                self.value(value, sought.beneath(removed))
            }
        }
    }

    fn borrowed(&mut self, place: &'e TypedExpr, sought: SoughtBorrow) -> bool {
        let depth = sought.depth;
        (depth == 0 && self.place(place)) || self.value(place, sought.at(depth.saturating_sub(1)))
    }

    fn place(&mut self, place: &'e TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => true,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lent_by_field_of(owner),
            TypedExprKind::Deref(reference) => self.value(reference, SoughtBorrow::outermost()),
            _ => self.borrows.constants.dropped_temporary(place).is_some(),
        }
    }

    fn lent_by_field_of(&mut self, owner: &'e TypedExpr) -> bool {
        if owner.ty.is_reference() {
            self.value(owner, SoughtBorrow::outermost())
        } else {
            self.place(owner)
        }
    }

    fn value(&mut self, value: &'e TypedExpr, sought: SoughtBorrow) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.local(*local, sought),
            TypedExprKind::Fn(function) => {
                (function.body.tail()).is_some_and(|tail| self.value(tail, sought))
            }
            _ => (sought.within(&value.ty, self.borrows.layers))
                .is_some_and(|sought| self.held(value, sought)),
        }
    }

    fn held(&mut self, value: &'e TypedExpr, sought: SoughtBorrow) -> bool {
        match &value.kind {
            TypedExprKind::Borrow(_, place) => self.borrowed(place, sought),
            TypedExprKind::Deref(reference) => self.value(reference, sought.beneath(1)),
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => self.field(value, sought),
            _ => match self.borrows.values.chosen_values(value) {
                Some(chosen) => self.chosen(chosen, sought),
                None => self.call_or_parts(value, sought),
            },
        }
    }

    fn chosen(&mut self, chosen: Vec<&'e TypedExpr>, sought: SoughtBorrow) -> bool {
        let values: Vec<bool> = (chosen.into_iter())
            .map(|value| self.value(value, sought))
            .collect();
        sought.is_short_among(&values)
    }

    fn call_or_parts(&mut self, value: &'e TypedExpr, sought: SoughtBorrow) -> bool {
        if let Some(call) = PassedCall::of(value) {
            return self.call(call, sought);
        }
        let layers = self.borrows.layers;
        let parts: Vec<bool> = (value.children().into_iter())
            .filter(|part| layers.hold_a_borrow(&part.ty, sought.depth))
            .map(|part| self.value(part, sought))
            .collect();
        sought.is_short_among(&parts)
    }

    fn field(&mut self, read: &'e TypedExpr, sought: SoughtBorrow) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &read.kind else {
            return false;
        };
        let owned = !self
            .borrows
            .layers
            .field_keeps_type(&owner.ty, &label.name, &read.ty);
        let held = sought.depth.saturating_sub(usize::from(owned));
        let within_owner = sought.at(held).beneath(owner.ty.reference_depth());
        (owned && sought.depth == 0 && self.lent_by_field_of(owner))
            || self.value(owner, within_owner)
    }

    fn call(&mut self, call: PassedCall<'e>, sought: SoughtBorrow) -> bool {
        match &call.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) => self.local(*closure, sought),
            _ => {
                let borrowing = self.borrows.calls.held_by_result(call, sought.depth);
                self.among(borrowing, call, sought)
            }
        }
    }

    fn among(
        &mut self,
        borrowing: Vec<BorrowingArgument>,
        call: PassedCall<'e>,
        sought: SoughtBorrow,
    ) -> bool {
        let layers = self.borrows.layers;
        let arguments: Vec<bool> = (borrowing.into_iter())
            .filter_map(|BorrowingArgument { position, depth }| {
                Some((call.arguments.get(position)?, depth))
            })
            .filter(|(argument, depth)| layers.hold_a_borrow_as_passed(argument, *depth))
            .map(|(argument, depth)| self.argument(argument, &argument.value.ty, sought.at(depth)))
            .collect();
        sought.is_short_among(&arguments)
    }

    fn local(&mut self, local: BindingId, sought: SoughtBorrow) -> bool {
        let borrows = self.borrows;
        let within =
            (borrows.sources.type_of(local)).and_then(|ty| sought.within(ty, borrows.layers));
        let Some(sought) = within else {
            return false;
        };
        if let Some(is_short) = self.locals.is_short((local, sought)) {
            return is_short;
        }
        self.locals.begin((local, sought));
        let is_short = self.bound_local(local, sought);
        if is_short {
            self.locals.settle_as_short((local, sought));
        } else {
            self.locals.settle_as_long((local, sought));
        }
        is_short
    }

    fn bound_local(&mut self, local: BindingId, sought: SoughtBorrow) -> bool {
        let borrows = self.borrows;
        let sources: Vec<bool> = (borrows.sources.of(local).iter())
            .filter(|source| source.may_lend(sought.depth, borrows.layers))
            .map(|source| self.source(local, *source, sought))
            .collect();
        sought.is_short_among(&sources)
    }

    fn source(&mut self, local: BindingId, source: BorrowSource<'e>, sought: SoughtBorrow) -> bool {
        match source {
            BorrowSource::Definition => !self.borrows.long_lived.contains(&local),
            BorrowSource::Closure => self.closure_parameter(local),
            BorrowSource::AnyCaller => true,
            BorrowSource::Value(value) => self.bound_to(value, sought),
            BorrowSource::Argument(argument, parameter) => {
                self.argument(argument, parameter, sought)
            }
            BorrowSource::Stored(argument) => self.argument(argument, &argument.value.ty, sought),
            BorrowSource::Callback(input) => self.callback(input, sought),
        }
    }

    fn closure_parameter(&self, local: BindingId) -> bool {
        self.tied.contains(&local) || !self.borrows.long_lived.contains(&local)
    }

    fn bound_to(&mut self, value: &'e TypedExpr, sought: SoughtBorrow) -> bool {
        self.value(value, sought)
            || (!self.borrows.layers.hold_a_borrow(&value.ty, 0) && self.place(value))
    }

    fn callback(&mut self, input: CallbackInput<'e>, sought: SoughtBorrow) -> bool {
        match self.borrows.calls.held_by_input(input, sought.depth) {
            InputBorrow::OfTheCall => true,
            InputBorrow::Of(borrowing) => self.among(borrowing, input.call, sought),
        }
    }
}
