use rustc_hash::FxHashSet;

use super::borrow_sources::BorrowSource;
use super::borrowing_argument::BorrowingArgument;
use super::call_borrows::{HeldBorrows, InputBorrow};
use super::callback_input::CallbackInput;
use super::definition_borrows::DefinitionBorrows;
use super::found_borrow::{FoundBorrow, FoundBorrows};
use super::kept_parts::KeptParts;
use super::local_verdicts::LocalVerdicts;
use super::passage::Passage;
use super::sought_borrow::SoughtBorrow;
use super::value_parts::{PassedValue, ValueParts};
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

    pub(super) fn argument(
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
        let inside = sought.at(sought.depth.saturating_sub(1));
        let mut found = Vec::new();
        if sought.depth == 0 {
            found.push(FoundBorrow {
                passage: Passage::Certain,
                is_short: self.place(place),
            });
        }
        if self.borrows.layers.hold_a_borrow(&place.ty, inside.depth) {
            found.push(FoundBorrow {
                passage: Passage::Certain,
                is_short: self.value(place, inside),
            });
        }
        FoundBorrows::new(found).make_short(sought)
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
        let parts = ValueParts::new(self.borrows, sought);
        match &value.kind {
            TypedExprKind::Borrow(_, place) => self.borrowed(place, sought),
            TypedExprKind::Deref(reference) => self.value(reference, sought.beneath(1)),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let read = (&value.ty, label.name.as_ref());
                self.field(owner, read, sought)
            }
            _ => match parts.call(value) {
                Some(call) => self.call(call, sought),
                None => self.among_parts(parts.of(value), sought),
            },
        }
    }

    fn field(
        &mut self,
        owner: &'e TypedExpr,
        (read, label): (&Type, &str),
        sought: SoughtBorrow,
    ) -> bool {
        match (self.borrows.layers).lent_by_field(&owner.ty, label, read) {
            Some(stored) => self.lent_field(owner, stored, sought),
            None => {
                let parts = ValueParts::new(self.borrows, sought);
                self.passed(parts.owner(owner, read)).is_short
            }
        }
    }

    fn lent_field(&mut self, owner: &'e TypedExpr, stored: &Type, sought: SoughtBorrow) -> bool {
        let inside = sought.at(sought.depth.saturating_sub(1));
        let mut found = Vec::new();
        if sought.depth == 0 {
            found.push(FoundBorrow {
                passage: Passage::Certain,
                is_short: self.lent_by_field_of(owner),
            });
        }
        if self.borrows.layers.hold_a_borrow(stored, inside.depth) {
            found.push(self.passed(ValueParts::new(self.borrows, inside).owner(owner, stored)));
        }
        FoundBorrows::new(found).make_short(sought)
    }

    fn among_parts(&mut self, parts: Vec<PassedValue<'e>>, sought: SoughtBorrow) -> bool {
        let found = parts.into_iter().map(|part| self.passed(part)).collect();
        FoundBorrows::new(found).make_short(sought)
    }

    fn passed(&mut self, part: PassedValue<'e>) -> FoundBorrow {
        FoundBorrow {
            passage: part.passage,
            is_short: self.value(part.value, part.sought),
        }
    }

    fn call(&mut self, call: PassedCall<'e>, sought: SoughtBorrow) -> bool {
        match &call.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) => self.local(*closure, sought),
            _ => {
                let held = self.borrows.calls.held_by_result(call, sought.depth);
                self.among(held, call, sought)
            }
        }
    }

    fn among(&mut self, held: HeldBorrows, call: PassedCall<'e>, sought: SoughtBorrow) -> bool {
        let mut found: Vec<FoundBorrow> = (held.arguments.into_iter())
            .filter_map(|borrowing| self.borrowing(borrowing, call, sought))
            .collect();
        if held.may_hold_a_long_one {
            found.push(FoundBorrow::POSSIBLY_LONG);
        }
        FoundBorrows::new(found).make_short(sought)
    }

    fn borrowing(
        &mut self,
        borrowing: BorrowingArgument,
        call: PassedCall<'e>,
        sought: SoughtBorrow,
    ) -> Option<FoundBorrow> {
        let BorrowingArgument {
            position,
            depth,
            passage,
        } = borrowing;
        let argument = (call.arguments.get(position))
            .filter(|argument| self.borrows.layers.hold_a_borrow_as_passed(argument, depth))?;
        let sought = sought.at(depth).passed_by(passage);
        let is_short = self.argument(argument, &argument.value.ty, sought);
        Some(FoundBorrow { passage, is_short })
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
        let found: Vec<FoundBorrow> = (borrows.sources.of(local).iter())
            .filter(|source| source.may_lend(sought.depth, borrows.layers))
            .map(|source| FoundBorrow {
                passage: source.passage(borrows.calls),
                is_short: self.source(local, *source, sought),
            })
            .collect();
        FoundBorrows::new(found).make_short(sought)
    }

    fn source(&mut self, local: BindingId, source: BorrowSource<'e>, sought: SoughtBorrow) -> bool {
        match source {
            BorrowSource::Definition | BorrowSource::Closure => {
                self.tied.contains(&local) || !self.borrows.long_lived.contains(&local)
            }
            BorrowSource::AnyCaller => true,
            BorrowSource::Value(value, bound) => {
                let parts = KeptParts::new(self.borrows.layers);
                self.bound_to(value, parts.sought_in(&value.ty, bound, sought))
            }
            BorrowSource::Argument(argument, parameter) => {
                self.argument(argument, parameter, sought)
            }
            BorrowSource::Stored(stored) => {
                let argument = stored.argument();
                self.argument(argument, &argument.value.ty, sought)
            }
            BorrowSource::Callback(input) => self.callback(input, sought),
        }
    }

    fn bound_to(&mut self, value: &'e TypedExpr, sought: SoughtBorrow) -> bool {
        self.value(value, sought)
            || (!self.borrows.layers.hold_a_borrow(&value.ty, 0) && self.place(value))
    }

    pub(super) fn callback(&mut self, input: CallbackInput<'e>, sought: SoughtBorrow) -> bool {
        match self.borrows.calls.held_by_input(input, sought.depth) {
            InputBorrow::OfTheCall => true,
            InputBorrow::Of(held) => self.among(held, input.call, sought),
        }
    }
}
