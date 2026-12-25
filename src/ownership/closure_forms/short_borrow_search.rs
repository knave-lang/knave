use rustc_hash::FxHashSet;

use super::borrow_question::BorrowQuestion;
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
use super::passed_argument::PassedArgument;
use super::searched_borrow::SearchedBorrow;
use super::sought_borrow::SoughtBorrow;
use super::tied_call::TiedCall;
use super::value_lenders::ValueLenders;
use super::verdict_search::VerdictSearch;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(super) struct ShortBorrowSearch<'s, 'e> {
    borrows: &'s DefinitionBorrows<'e>,
    tied: &'s FxHashSet<BindingId>,
    question: BorrowQuestion<'e>,
    verdicts: BorrowVerdicts<'e>,
}

impl<'s, 'e> ShortBorrowSearch<'s, 'e> {
    pub(super) fn new(
        borrows: &'s DefinitionBorrows<'e>,
        tied: &'s FxHashSet<BindingId>,
        question: BorrowQuestion<'e>,
    ) -> Self {
        Self {
            borrows,
            tied,
            question,
            verdicts: BorrowVerdicts::default(),
        }
    }

    pub(super) fn is_result(&mut self, value: &'e TypedExpr) -> bool {
        self.value(value, SoughtBorrow::OUTERMOST)
    }

    pub(super) fn argument(
        &mut self,
        argument: PassedArgument<'e>,
        sought: SoughtBorrow,
    ) -> Judgement {
        let value = argument.value();
        if argument.lends_a_place() {
            self.borrowed(value, sought)
        } else {
            let sought = sought.beneath(argument.layers_removed());
            self.value(value, sought).into()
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
        if sought.depth().is_outermost() {
            found.push(FoundBorrow::certain(self.place(place).into()));
        }
        found.extend(inside.map(|inside| self.lending(inside)));
        self.question.among(found, sought)
    }

    fn place(&mut self, place: &'e TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.question.about_a_local(*local).is_short
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lent_by_field_of(owner),
            TypedExprKind::Deref(reference) => self.value(reference, SoughtBorrow::OUTERMOST),
            _ => {
                let is_dropped = self.borrows.constants.dropped_temporary(place).is_some();
                self.question.about_a_temporary(is_dropped.into()).is_short
            }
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
            _ if matches!(self.question, BorrowQuestion::MayComeOutOf(block)
                if block.results_in(value)) =>
            {
                true
            }
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.local(*local, sought),
            TypedExprKind::Fn(function) => {
                (function.body.tail()).is_some_and(|tail| self.value(tail, sought))
            }
            _ if self.question.is_about_a_block()
                && self.borrows.layers.are_hidden_in(&value.ty) =>
            {
                self.hidden(value)
            }
            _ => (sought.within(&value.ty, self.borrows.layers)).is_some_and(|sought| {
                let site = BorrowSite::Value(value);
                self.verdict(SearchedBorrow { site, sought })
            }),
        }
    }

    fn hidden(&mut self, value: &'e TypedExpr) -> bool {
        let tied = TiedCall::in_value(value, self.borrows.aliases, self.tied);
        tied.is_some_and(|call| self.tied_call(call).is_short)
            || (value.children().into_iter()).any(|child| self.is_result(child))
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
            None => {
                let question = self.question;
                let values = lenders.of(value).into_iter();
                question.among(values.map(|value| self.lending(value)), sought)
            }
        }
    }

    fn lending(&mut self, lending: LendingValue<'e>) -> FoundBorrow {
        FoundBorrow {
            passage: lending.passage,
            judgement: Judgement::from(self.value(lending.value, lending.sought)),
        }
    }

    fn call(&mut self, call: PassedCall<'e>, sought: SoughtBorrow) -> Judgement {
        if let Some(call) = TiedCall::of(call, self.borrows.aliases, self.tied) {
            return self.tied_call(call);
        }
        match &call.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) if !self.question.is_about_a_block() => {
                self.local(*closure, sought).into()
            }
            _ => {
                let calls = self.borrows.calls;
                let held = calls.lenders_sought_by(self.question, call, sought.depth());
                self.among(held, call, sought)
            }
        }
    }

    fn tied_call(&mut self, call: TiedCall<'e>) -> Judgement {
        if let Some(question) = self.question.of_what_is_lent_to(call.closure) {
            return Self::new(self.borrows, self.tied, question).tied_call(call);
        }
        let question = self.question;
        let found = (call.lent.into_iter())
            .map(|argument| self.argument(argument, SoughtBorrow::OUTERMOST))
            .map(FoundBorrow::certain);
        question.among(found, SoughtBorrow::OUTERMOST)
    }

    fn among(
        &mut self,
        held: LendingArguments,
        call: PassedCall<'e>,
        sought: SoughtBorrow,
    ) -> Judgement {
        let sought = held.sought_in_each(sought);
        let mut found: Vec<FoundBorrow> = (held.each())
            .filter_map(|borrowing| self.borrowing(borrowing, call, sought))
            .collect();
        found.extend(held.long_one());
        self.question.among(found, sought)
    }

    fn borrowing(
        &mut self,
        borrowing: BorrowingArgument,
        call: PassedCall<'e>,
        sought: SoughtBorrow,
    ) -> Option<FoundBorrow> {
        let argument = PassedArgument::lending(borrowing, call, self.borrows.layers)?;
        let sought = sought.passed_at(borrowing.depth, borrowing.passage);
        Some(FoundBorrow {
            passage: borrowing.passage,
            judgement: self.argument(argument, sought),
        })
    }

    fn local(&mut self, local: BindingId, sought: SoughtBorrow) -> bool {
        if (self.question.ending_block()).is_some_and(|block| !block.binds_in_its_body(local)) {
            return false;
        }
        let borrows = self.borrows;
        let within =
            (borrows.sources.type_of(local)).and_then(|ty| sought.within(ty, borrows.layers));
        within.is_some_and(|sought| {
            let site = BorrowSite::Local(local);
            self.verdict(SearchedBorrow { site, sought })
        })
    }

    fn bound_local(&mut self, local: BindingId, sought: SoughtBorrow) -> Judgement {
        let borrows = self.borrows;
        let question = self.question;
        let found = (borrows.sources.of(local).iter())
            .filter(|source| source.may_lend(sought.depth(), borrows.layers))
            .map(|source| FoundBorrow {
                passage: source.passage(borrows.calls),
                judgement: self.source(local, *source, sought),
            });
        question.among(found, sought)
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
                self.question.about(is_short.into())
            }
            BorrowSource::AnyCaller => self.question.about(true.into()),
            BorrowSource::Value(value, bound) => {
                let parts = KeptParts::new(self.borrows.layers);
                self.value(value, parts.sought_in(&value.ty, bound, sought))
                    .into()
            }
            BorrowSource::Argument(argument) => self.argument(argument, sought),
            BorrowSource::Stored(stored) => self.argument(stored.argument(), sought),
            BorrowSource::Callback(input) => self.callback(input, sought),
        }
    }

    pub(super) fn callback(&mut self, input: CallbackInput<'e>, sought: SoughtBorrow) -> Judgement {
        match self.borrows.calls.held_by_input(input, sought.depth()) {
            InputBorrow::OfTheCall => self.question.about(true.into()),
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

    fn presumes_short(&self, repeated: SoughtBorrow) -> bool {
        matches!(self.question, BorrowQuestion::IsShort) && repeated.is_in_a_part()
    }
}
