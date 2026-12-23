use super::integer_literal_keys::IntegerLiteralKeys;
use super::query_literals::QueryLiterals;
use super::{
    DeferredKeyBorrows, LiteralKinds, MissingTraitReports, OpenUnknowns, ProgramRustTypeLookups,
    TraitSatisfaction, TypeUnification, UnificationTrials, UnknownResolution, Unknowns,
};
use crate::core::BorrowTrait;
use crate::source::Span;
use crate::types::key_borrow::KeyBorrow;
use crate::types::ty::{Bound, Type};

struct TypeMatch {
    offered: Type,
    wanted: Type,
}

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

    fn settle_types(&mut self, accepted: &TypeMatch, span: Span) {
        let unified = self
            .context
            .unify(&accepted.offered, &accepted.wanted, span);
        debug_assert!(unified.is_ok(), "the trial accepted the two types");
    }

    fn may_dereference_in_rust(&self, borrow: &KeyBorrow) -> bool {
        [&borrow.key, borrow.query()]
            .into_iter()
            .any(|side| self.context.holds_a_rust_type_of_the_program(side))
    }

    fn accepted_match(&mut self, borrow: &KeyBorrow) -> Option<TypeMatch> {
        self.whole_key_match(borrow)
            .or_else(|| self.lent_match(borrow))
            .or_else(|| self.dereferenced_match(borrow))
    }

    fn whole_key_match(&self, borrow: &KeyBorrow) -> Option<TypeMatch> {
        let query = borrow.query();
        let whole_key = Self::lent_key(&borrow.key, query).clone();
        self.first_match(vec![whole_key], query, borrow.span)
    }

    fn lent_match(&mut self, borrow: &KeyBorrow) -> Option<TypeMatch> {
        let lent = self.types_lent_by(&borrow.key);
        self.first_match(lent, borrow.query(), borrow.span)
    }

    fn lent_key<'k>(key: &'k Type, query: &Type) -> &'k Type {
        if query.is_reference() {
            key
        } else {
            key.referent()
        }
    }

    fn dereferenced_match(&mut self, borrow: &KeyBorrow) -> Option<TypeMatch> {
        let key = &borrow.key;
        if !self.lends_only_itself(key) {
            return None;
        }
        let held = self.types_held_by(borrow.query());
        self.first_match(held, key, borrow.span)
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

    fn first_match(&self, offered: Vec<Type>, wanted: &Type, span: Span) -> Option<TypeMatch> {
        let accepted = (offered.into_iter()).find(|offer| self.could_match(offer, wanted, span))?;
        Some(TypeMatch {
            offered: accepted,
            wanted: wanted.clone(),
        })
    }

    fn could_match(&self, offered: &Type, wanted: &Type, span: Span) -> bool {
        !IntegerLiteralKeys::new(&*self.context).meet_a_float(offered, wanted)
            && self.context.could_unify(offered, wanted, span)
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
        let query = QueryLiterals::new(&*self.context).typed_as_in(borrow.query(), &borrow.key);
        let bound = self.borrow_of(&query);
        self.context
            .report_missing_trait(&bound, &borrow.key, borrow.span);
    }
}
