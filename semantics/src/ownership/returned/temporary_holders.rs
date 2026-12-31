use rustc_hash::FxHashSet;

use super::dropped_names::DroppedNames;
use super::lent_to_result::LentToResult;
use super::returned_value::{ResultType, ReturnedValue};
use super::values::DirectLoans;
use super::walks::ReturningFunction;
use crate::core::BindingId;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::ownership::call_result_sources::CallResultSources;
use crate::ownership::held_parts::HeldParts;
use crate::ownership::loan_slots::{AddedReference, CoercedReferences, FieldReads, WantedSlots};
use crate::ownership::result_source::ResultSource;
use crate::types::owners::BuiltParts;
use crate::types::{
    DefinitionTable, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct TemporaryHolders<'p> {
    program: &'p TypedProgram,
    sources: CallResultSources<'p>,
    held: HeldParts<'p>,
    fields: FieldReads<'p>,
    loans: DirectLoans<'p>,
    parts: BuiltParts<'p>,
}

impl<'p> TemporaryHolders<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            sources: CallResultSources::new(program),
            held: HeldParts::new(program),
            fields: FieldReads::new(program),
            loans: DirectLoans::new(program, definitions),
            parts: BuiltParts::new(program, definitions),
        }
    }

    pub fn lent_to_the_result_of(&self, function: ReturningFunction<'p>) -> Vec<LentToResult> {
        (function.result().into_iter())
            .filter(|result| self.program.type_holds_borrow(&result.ty))
            .filter_map(|_| ReturnedValue::of(function))
            .flat_map(|returned| HolderWalk::new(self, &returned).lent_to(&returned))
            .collect()
    }

    fn lends_its_owner(&self, read: &TypedExpr) -> bool {
        self.fields.added_reference(read) == AddedReference::ToTheField
    }

    fn copies_a_stored_reference(&self, read: &TypedExpr) -> bool {
        self.fields.added_reference(read) == AddedReference::ToACopy
    }
}

struct HolderWalk<'w, 'p> {
    holders: &'w TemporaryHolders<'p>,
    bound: BoundLocals<'w, 'p, 'p>,
    names: DroppedNames<'p>,
    followed: FxHashSet<(BindingId, WantedSlots)>,
    result: ResultType,
    lent: Vec<LentToResult>,
}

impl<'w, 'p> HolderWalk<'w, 'p> {
    fn new(holders: &'w TemporaryHolders<'p>, returned: &ReturnedValue<'p>) -> Self {
        Self {
            holders,
            bound: BoundLocals::in_body(&returned.function.body, &holders.parts),
            names: DroppedNames::of(returned.function, holders.program),
            followed: FxHashSet::default(),
            result: returned.result,
            lent: Vec::new(),
        }
    }

    fn lent_to(mut self, returned: &ReturnedValue<'p>) -> Vec<LentToResult> {
        self.follow(returned.value, &returned.wanted);
        self.lent
    }

    fn follow(&mut self, value: &'p TypedExpr, wanted: &WantedSlots) {
        if !wanted.is_empty() && self.holders.program.type_holds_borrow(&value.ty) {
            self.follow_a_borrower(value, wanted);
        }
    }

    fn follow_a_borrower(&mut self, value: &'p TypedExpr, wanted: &WantedSlots) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.follow_a_name((*binding, value), wanted);
            }
            TypedExprKind::Borrow(_, lent) => self.follow_a_loan((value, lent), wanted),
            TypedExprKind::Control(control) => {
                self.follow_the_results(control.results(), value, wanted);
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if wanted.take_the_reference() =>
            {
                self.follow_a_lent_field(owner, value, wanted);
            }
            TypedExprKind::Struct(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Try { .. } => self.follow_the_held_parts(value, wanted),
            _ => self.follow_a_call(value, wanted),
        }
    }

    fn follow_the_results(
        &mut self,
        results: impl IntoIterator<Item = &'p TypedExpr>,
        read_as: &TypedExpr,
        wanted: &WantedSlots,
    ) {
        for result in results {
            self.follow_as(result, read_as, wanted);
        }
    }

    fn follow_a_lent_field(
        &mut self,
        owner: &'p TypedExpr,
        read: &'p TypedExpr,
        wanted: &WantedSlots,
    ) {
        if self.holders.lends_its_owner(read) {
            self.collect_an_owner((read, owner));
        } else if self.returns_a_copy(read) {
            self.lent.push(LentToResult::temporary(read));
        } else {
            self.follow_the_held_parts(read, wanted);
        }
    }

    fn follow_the_held_parts(&mut self, holder: &'p TypedExpr, wanted: &WantedSlots) {
        for (part, wanted) in self.holders.held.of(holder, wanted) {
            self.follow(part, &wanted);
        }
    }

    fn follow_a_name(&mut self, (binding, name): (BindingId, &'p TypedExpr), wanted: &WantedSlots) {
        if self.followed.insert((binding, wanted.clone())) {
            self.follow_a_binding(name, wanted);
        }
    }

    fn follow_a_binding(&mut self, name: &'p TypedExpr, wanted: &WantedSlots) {
        match self.bound.of(name) {
            Some(BoundLocal::Value(bound)) => self.follow_as(bound, name, wanted),
            Some(BoundLocal::LoopBinder(looped)) => self.follow_as(looped.start, name, wanted),
            Some(
                BoundLocal::Whole(_, taken)
                | BoundLocal::PartOf(_, taken)
                | BoundLocal::Untraced(taken),
            ) => {
                let wanted = (self.holders.held).of_the_match(taken, name, wanted);
                self.follow(taken.matched(), &wanted);
            }
            Some(BoundLocal::Unresolved) | None => {}
        }
    }

    fn follow_as(&mut self, value: &'p TypedExpr, read_as: &TypedExpr, wanted: &WantedSlots) {
        let coerced = CoercedReferences::between(&value.ty, &read_as.ty);
        self.follow(value, &coerced.behind(wanted));
    }

    fn follow_a_call(&mut self, call: &'p TypedExpr, wanted: &WantedSlots) {
        match &call.kind {
            TypedExprKind::Call(callee, _) if let TypedExprKind::Fn(run) = &callee.kind => {
                self.follow_the_results(run.body.tail(), call, wanted);
            }
            _ => {
                self.follow_the_arguments(call, wanted);
                self.follow_the_closures(call, wanted);
            }
        }
    }

    fn follow_the_closures(&mut self, call: &'p TypedExpr, wanted: &WantedSlots) {
        for (result, wanted) in self.holders.sources.closure_results(call, wanted) {
            self.follow(result, &wanted);
        }
    }

    fn follow_the_arguments(&mut self, call: &'p TypedExpr, wanted: &WantedSlots) {
        for source in (self.holders.sources.of(call, wanted))
            .into_iter()
            .flatten()
        {
            self.follow_an_argument(&source);
        }
    }

    fn follow_an_argument(&mut self, source: &ResultSource<'p>) {
        let argument = source.argument();
        if argument.ty.is_reference() {
            self.follow(argument, source.wanted());
        } else if source.lives_with_its_result() {
            self.collect((argument, argument));
        } else {
            self.follow(argument, source.wanted());
        }
    }

    fn follow_a_loan(
        &mut self,
        (borrow, lent): (&'p TypedExpr, &'p TypedExpr),
        wanted: &WantedSlots,
    ) {
        if wanted.take_the_reference() {
            self.collect((borrow, lent));
        } else {
            self.follow(lent, &wanted.of_the_referent());
        }
    }

    fn collect(&mut self, (borrow, lent): (&'p TypedExpr, &'p TypedExpr)) {
        match &lent.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                self.collect_an_owner((borrow, owner));
            }
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => {
                let bound = self.bound.of(lent);
                (self.lent).extend(self.names.lent_by((borrow, lent), bound));
            }
            _ if self.holders.loans.dangle_from_the_holder(lent) => {
                self.lent.push(LentToResult::temporary(lent))
            }
            _ => {}
        }
    }

    fn collect_an_owner(&mut self, (borrow, owner): (&'p TypedExpr, &'p TypedExpr)) {
        match owner.ty.depth_of_references_and_muts().checked_sub(1) {
            Some(crossed) => {
                let innermost = CoercedReferences::from(crossed).behind(&WantedSlots::all());
                self.follow(owner, &innermost);
            }
            None => self.collect((borrow, owner)),
        }
    }

    fn returns_a_copy(&self, read: &TypedExpr) -> bool {
        self.result == ResultType::WrittenInRust && self.holders.copies_a_stored_reference(read)
    }
}
