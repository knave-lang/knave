use super::key_match::KeyMatch;
use super::key_match_trial::KeyMatchTrial;
use super::open_query_types::OpenQueryTypes;
use super::{
    DeferredKeyBorrows, KeyBorrows, LiteralKinds, MissingTraitReports, OpenUnknowns,
    ProgramRustTypeLookups, TraitSatisfaction, TypeUnification, UnificationTrials,
    UnknownResolution, Unknowns,
};
use crate::core::BorrowTrait;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::discharge_rechecks::DischargeRechecks;
use crate::types::key_borrow::KeyBorrow;
use crate::types::sources::FormContext;
use crate::types::ty::{Bound, Type};
use crate::types::unifier::DeferredEquality;

type CandidateKind<Check> = fn(&mut Check, &KeyBorrow) -> Vec<KeyMatch>;

pub(in crate::types) struct KeyBorrowCheck<'c, C> {
    context: &'c mut C,
}

impl<'c, C> KeyBorrowCheck<'c, C>
where
    C: UnknownResolution
        + TraitSatisfaction
        + MissingTraitReports
        + OpenUnknowns
        + LiteralKinds
        + TypeUnification
        + UnificationTrials
        + Unknowns
        + DeferredKeyBorrows
        + ProgramRustTypeLookups,
{
    const ORDERED_CANDIDATES: [CandidateKind<Self>; 3] = [
        Self::whole_key,
        Self::lent_types,
        Self::dereferenced_queries,
    ];

    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(in crate::types) fn check(&mut self, borrow: &KeyBorrow) {
        let resolved = self.resolved(borrow);
        if !resolved.is_decided() {
            self.check_undecided(&resolved);
        } else if self.accepted_match(&resolved).is_none() {
            self.refuse(resolved);
        }
    }

    pub(in crate::types) fn check_undecided(&mut self, borrow: &KeyBorrow) {
        let resolved = self.resolved(borrow);
        if self.waits_for_a_type(&resolved) {
            self.context.defer_key_borrow(resolved);
        } else if !resolved.is_of_a_type_parameter() {
            self.settle_or_refuse(resolved);
        }
    }

    fn resolved(&self, borrow: &KeyBorrow) -> KeyBorrow {
        borrow.resolved_with(|side| self.context.resolve(side))
    }

    fn waits_for_a_type(&self, borrow: &KeyBorrow) -> bool {
        self.context.is_open(&borrow.key)
            || self.context.is_open(borrow.argument.innermost_referent())
    }

    fn settle_or_refuse(&mut self, borrow: KeyBorrow) {
        if let Some(accepted) = self.accepted_match(&borrow) {
            self.settle_types(&accepted, borrow.span);
        } else if !self.may_dereference_in_rust(&borrow) {
            self.refuse(borrow);
        }
    }

    fn settle_types(&mut self, accepted: &KeyMatch, span: Span) {
        let unified = (self.context).unify(&accepted.key, &accepted.query, span);
        debug_assert!(unified.is_ok(), "the trial accepted the two types");
    }

    fn may_dereference_in_rust(&self, borrow: &KeyBorrow) -> bool {
        [&borrow.key, borrow.query()]
            .into_iter()
            .any(|side| self.context.holds_a_rust_type_of_the_program(side))
    }

    fn accepted_match(&mut self, borrow: &KeyBorrow) -> Option<KeyMatch> {
        Self::ORDERED_CANDIDATES.into_iter().find_map(|kind| {
            let candidates = kind(self, borrow);
            self.first_accepted(candidates, borrow.span)
        })
    }

    fn first_accepted(&self, candidates: Vec<KeyMatch>, span: Span) -> Option<KeyMatch> {
        let trial = KeyMatchTrial::new(&*self.context, span);
        (candidates.into_iter()).find(|candidate| trial.accepts(candidate))
    }

    fn candidates(&mut self, borrow: &KeyBorrow) -> Vec<KeyMatch> {
        (Self::ORDERED_CANDIDATES.into_iter())
            .flat_map(|kind| kind(self, borrow))
            .collect()
    }

    fn whole_key(&mut self, borrow: &KeyBorrow) -> Vec<KeyMatch> {
        let query = borrow.query();
        vec![KeyMatch {
            key: Self::lent_key(&borrow.key, query).clone(),
            query: query.clone(),
        }]
    }

    fn lent_key<'k>(key: &'k Type, query: &Type) -> &'k Type {
        if query.is_reference() {
            key
        } else {
            key.referent()
        }
    }

    fn lent_types(&mut self, borrow: &KeyBorrow) -> Vec<KeyMatch> {
        (self.types_lent_by(&borrow.key).into_iter())
            .map(|key| KeyMatch {
                key,
                query: borrow.query().clone(),
            })
            .collect()
    }

    fn dereferenced_queries(&mut self, borrow: &KeyBorrow) -> Vec<KeyMatch> {
        if !self.lends_only_itself(&borrow.key) {
            return Vec::new();
        }
        (self.types_held_by(borrow.query()).into_iter())
            .map(|query| KeyMatch {
                key: borrow.key.clone(),
                query,
            })
            .collect()
    }

    fn lends_only_itself(&mut self, key: &Type) -> bool {
        !key.is_reference() && self.types_lent_by(key).is_empty()
    }

    fn types_held_by(&mut self, holder: &Type) -> Vec<Type> {
        let held = match holder {
            Type::Ref(_, held) | Type::Mut(_, held) => vec![held.as_ref().clone()],
            _ => self.types_lent_by(holder),
        };
        (held.into_iter())
            .flat_map(|held| {
                let further = self.types_held_by(&held);
                std::iter::once(held).chain(further)
            })
            .collect()
    }

    fn types_lent_by(&mut self, lender: &Type) -> Vec<Type> {
        if matches!(lender, Type::Var(_)) {
            return Vec::new();
        }
        let any = self.context.fresh();
        let fitting = self
            .context
            .fitting_arguments(&self.borrow_of(&any), lender);
        (fitting.into_iter())
            .filter(|lent| self.context.satisfies(&self.borrow_of(lent), lender))
            .collect()
    }

    fn borrow_of(&self, query: &Type) -> Bound {
        let binding = self
            .context
            .trait_at_path(BorrowTrait::PATH)
            .expect("the prelude defines borrow");
        Bound::with_argument(binding, query.clone())
    }

    fn refuse(&mut self, borrow: KeyBorrow) {
        if borrow.key.has_vars() {
            return self.context.defer_key_borrow(borrow);
        }
        let candidates = self.candidates(&borrow);
        let trial = KeyMatchTrial::new(&*self.context, borrow.span);
        let query = OpenQueryTypes::of_refused(&candidates, trial).typed(borrow.query());
        let bound = self.borrow_of(&query);
        self.context
            .report_missing_trait(&bound, &borrow.key, borrow.span);
    }
}

impl<C: FormContext> KeyBorrows for C {
    fn require_key_borrow(&mut self, map: &Collection, argument: &Type, span: Span) {
        KeyBorrowCheck::new(self).check(&KeyBorrow {
            key: map.key().clone(),
            argument: argument.clone(),
            span,
        });
    }
}

impl<C: FormContext> DischargeRechecks for C {
    fn take_deferred_equalities(&mut self) -> Vec<DeferredEquality> {
        self.unifier_mut().take_deferred()
    }

    fn plain_mismatch(&mut self, expected: &Type, found: &Type, span: Span) -> Diagnostic {
        self.unification().plain_mismatch(expected, found, span)
    }

    fn recheck_key_borrows(&mut self) {
        for borrow in std::mem::take(&mut self.deferred_mut().borrows.of_keys) {
            KeyBorrowCheck::new(self).check_undecided(&borrow);
        }
    }
}
