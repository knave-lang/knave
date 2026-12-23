use rustc_hash::FxHashSet;

use super::borrow_site::BorrowSite;
use super::borrow_source::BorrowSource;
use super::borrow_verdicts::BorrowVerdicts;
use super::borrowing_argument::BorrowingArgument;
use super::callback_input::CallbackInput;
use super::definition_borrows::DefinitionBorrows;
use super::found_borrow::FoundBorrow;
use super::input_borrow::InputBorrow;
use super::judgement::Judgement;
use super::kept_parts::KeptParts;
use super::lending_arguments::LendingArguments;
use super::lending_value::LendingValue;
use super::passage::Passage;
use super::searched_borrow::SearchedBorrow;
use super::shortness_decision::ShortnessDecision;
use super::sought_borrow::SoughtBorrow;
use super::value_lenders::ValueLenders;
use super::verdict_search::VerdictSearch;
use crate::core::BindingId;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub(super) struct ShortBorrowSearch<'s, 'e> {
    borrows: &'s DefinitionBorrows<'e>,
    tied: &'s FxHashSet<BindingId>,
    verdicts: BorrowVerdicts<'e>,
}

impl<'s, 'e> ShortBorrowSearch<'s, 'e> {
    pub(super) fn new(borrows: &'s DefinitionBorrows<'e>, tied: &'s FxHashSet<BindingId>) -> Self {
        Self {
            borrows,
            tied,
            verdicts: BorrowVerdicts::default(),
        }
    }

    pub(super) fn argument(
        &mut self,
        argument: &'e TypedArgument,
        parameter: &Type,
        sought: SoughtBorrow,
    ) -> Judgement {
        let value = &argument.value;
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.borrowed(value, sought),
            _ => {
                let layers = value.ty.reference_depth();
                let removed = layers.saturating_sub(parameter.reference_depth());
                self.value(value, sought.beneath(removed)).into()
            }
        }
    }

    fn borrowed(&mut self, place: &'e TypedExpr, sought: SoughtBorrow) -> Judgement {
        let inside = ValueLenders::new(self.borrows, sought.inside_one_layer()).whole(place);
        self.borrow_of(place, inside, sought)
    }

    fn borrow_of(
        &mut self,
        place: &'e TypedExpr,
        inside: Option<LendingValue<'e>>,
        sought: SoughtBorrow,
    ) -> Judgement {
        let mut found = Vec::new();
        if sought.is_outermost() {
            found.push(FoundBorrow {
                passage: Passage::Certain,
                judgement: Judgement::from(self.place(place)),
            });
        }
        found.extend(inside.map(|inside| self.lending(inside)));
        ShortnessDecision::among(found).judgement(sought)
    }

    fn place(&mut self, place: &'e TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => true,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lent_by_field_of(owner),
            TypedExprKind::Deref(reference) => self.value(reference, SoughtBorrow::OUTERMOST),
            _ => self.borrows.constants.dropped_temporary(place).is_some(),
        }
    }

    fn lent_by_field_of(&mut self, owner: &'e TypedExpr) -> bool {
        if owner.ty.is_reference() {
            self.value(owner, SoughtBorrow::OUTERMOST)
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
            _ => (sought.within(&value.ty, self.borrows.layers)).is_some_and(|sought| {
                let site = BorrowSite::Value(value);
                self.verdict(SearchedBorrow { site, sought })
            }),
        }
    }

    fn held(&mut self, value: &'e TypedExpr, sought: SoughtBorrow) -> Judgement {
        match &value.kind {
            TypedExprKind::Borrow(_, place) => self.borrowed(place, sought),
            TypedExprKind::Deref(reference) => self.value(reference, sought.beneath(1)).into(),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                match (self.borrows.layers).lent_by_field(&owner.ty, &label.name, &value.ty) {
                    Some(stored) => {
                        let inside = ValueLenders::new(self.borrows, sought.inside_one_layer());
                        self.borrow_of(value, inside.stored(owner, stored), sought)
                    }
                    None => {
                        let lenders = ValueLenders::new(self.borrows, sought);
                        self.lending(lenders.owner(owner, &value.ty)).judgement
                    }
                }
            }
            _ => self.held_by_lenders(value, sought),
        }
    }

    fn held_by_lenders(&mut self, value: &'e TypedExpr, sought: SoughtBorrow) -> Judgement {
        let lenders = ValueLenders::new(self.borrows, sought);
        match lenders.call(value) {
            Some(call) => self.call(call, sought),
            None => self.among_values(lenders.of(value), sought),
        }
    }

    fn among_values(&mut self, values: Vec<LendingValue<'e>>, sought: SoughtBorrow) -> Judgement {
        let found = values.into_iter().map(|value| self.lending(value));
        ShortnessDecision::among(found).judgement(sought)
    }

    fn lending(&mut self, lending: LendingValue<'e>) -> FoundBorrow {
        FoundBorrow {
            passage: lending.passage,
            judgement: Judgement::from(self.value(lending.value, lending.sought)),
        }
    }

    fn call(&mut self, call: PassedCall<'e>, sought: SoughtBorrow) -> Judgement {
        match &call.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) => self.local(*closure, sought).into(),
            _ => {
                let held = self.borrows.calls.held_by_result(call, sought.depth());
                self.among(held, call, sought)
            }
        }
    }

    fn among(
        &mut self,
        held: LendingArguments,
        call: PassedCall<'e>,
        sought: SoughtBorrow,
    ) -> Judgement {
        let mut found: Vec<FoundBorrow> = (held.each())
            .filter_map(|borrowing| self.borrowing(borrowing, call, sought))
            .collect();
        if held.may_hold_a_long_one() {
            found.push(FoundBorrow {
                passage: Passage::Possible,
                judgement: Judgement::from(false),
            });
        }
        ShortnessDecision::among(found).judgement(sought)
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
        let sought = sought.passed_at(depth, passage);
        let judgement = self.argument(argument, &argument.value.ty, sought);
        Some(FoundBorrow { passage, judgement })
    }

    fn local(&mut self, local: BindingId, sought: SoughtBorrow) -> bool {
        let borrows = self.borrows;
        let within =
            (borrows.sources.type_of(local)).and_then(|ty| sought.within(ty, borrows.layers));
        let Some(sought) = within else {
            return false;
        };
        let site = BorrowSite::Local(local);
        self.verdict(SearchedBorrow { site, sought })
    }

    fn bound_local(&mut self, local: BindingId, sought: SoughtBorrow) -> Judgement {
        let borrows = self.borrows;
        let found = (borrows.sources.of(local).iter())
            .filter(|source| source.may_lend(sought.depth(), borrows.layers))
            .map(|source| FoundBorrow {
                passage: source.passage(borrows.calls),
                judgement: self.source(local, *source, sought),
            });
        ShortnessDecision::among(found).judgement(sought)
    }

    fn source(
        &mut self,
        local: BindingId,
        source: BorrowSource<'e>,
        sought: SoughtBorrow,
    ) -> Judgement {
        match source {
            BorrowSource::Definition | BorrowSource::Closure => {
                let is_short =
                    self.tied.contains(&local) || !self.borrows.long_lived.contains(&local);
                is_short.into()
            }
            BorrowSource::AnyCaller => true.into(),
            BorrowSource::Value(value, bound) => {
                let parts = KeptParts::new(self.borrows.layers);
                self.value(value, parts.sought_in(&value.ty, bound, sought))
                    .into()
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

    pub(super) fn callback(&mut self, input: CallbackInput<'e>, sought: SoughtBorrow) -> Judgement {
        match self.borrows.calls.held_by_input(input, sought.depth()) {
            InputBorrow::OfTheCall => true.into(),
            InputBorrow::Of(held) => self.among(held, input.call, sought),
        }
    }
}

impl<'e> VerdictSearch<'e> for ShortBorrowSearch<'_, 'e> {
    fn judged(&mut self, borrow: SearchedBorrow<'e>) -> Judgement {
        match borrow.site {
            BorrowSite::Local(local) => self.bound_local(local, borrow.sought),
            BorrowSite::Value(value) => self.held(value, borrow.sought),
        }
    }

    fn verdicts(&mut self) -> &mut BorrowVerdicts<'e> {
        &mut self.verdicts
    }
}
