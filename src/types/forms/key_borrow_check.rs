use super::integer_literal_keys::IntegerLiteralKeys;
use super::{
    DeferredKeyBorrows, LiteralKinds, MissingTraitReports, OpenUnknowns, ProgramRustTypeLookups,
    TraitSatisfaction, TypeUnification, UnknownResolution, Unknowns,
};
use crate::core::BorrowTrait;
use crate::source::Span;
use crate::types::erased_text::ErasedText;
use crate::types::key_borrow::KeyBorrow;
use crate::types::ty::{Bound, Type};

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
        } else if !self.is_borrowed(&resolved) {
            self.refuse(resolved);
        }
    }

    pub(in crate::types) fn check_undecided(&mut self, borrow: &KeyBorrow) {
        let resolved = self.resolved(borrow);
        if self.waits_for_a_type(&resolved) {
            self.context.defer_key_borrow(resolved);
        } else if !self.is_borrowed(&resolved) && !self.may_dereference_in_rust(&resolved) {
            self.settle_literals_beside_text(&resolved);
            self.refuse(resolved);
        }
    }

    fn resolved(&self, borrow: &KeyBorrow) -> KeyBorrow {
        borrow.resolved_with(|side| self.context.resolve(side))
    }

    fn may_dereference_in_rust(&self, borrow: &KeyBorrow) -> bool {
        [&borrow.key, borrow.query()]
            .into_iter()
            .any(|side| self.context.holds_a_rust_type_of_the_program(side))
    }

    fn waits_for_a_type(&self, borrow: &KeyBorrow) -> bool {
        self.context.is_open(&borrow.key)
            || self.context.is_open(borrow.argument.innermost_referent())
    }

    fn is_borrowed(&mut self, borrow: &KeyBorrow) -> bool {
        let (KeyBorrow { key, span, .. }, query) = (borrow, borrow.query());
        let lent = Self::lent_key(key, query);
        matches!(key, Type::Generic(_))
            || matches!(query, Type::Generic(_))
            || self.unifies(lent, query, *span)
            || self.lends_through_a_row(borrow)
            || self.dereferences_to_the_key(borrow)
    }

    fn lent_key<'k>(key: &'k Type, query: &Type) -> &'k Type {
        if query.is_reference() {
            key
        } else {
            key.referent()
        }
    }

    fn lends_through_a_row(&mut self, borrow: &KeyBorrow) -> bool {
        let (KeyBorrow { key, span, .. }, query) = (borrow, borrow.query());
        self.types_lent_by(key)
            .iter()
            .any(|lent| self.unifies(lent, query, *span) && self.lends(key, query))
    }

    fn types_lent_by(&mut self, lender: &Type) -> Vec<Type> {
        if matches!(lender, Type::Var(_)) {
            return Vec::new();
        }
        let any = self.context.fresh();
        self.context
            .fitting_arguments(&self.borrow_of(&any), lender)
    }

    fn lends(&self, key: &Type, query: &Type) -> bool {
        let bound = self.borrow_of(&self.context.resolve(query));
        self.context.satisfies(&bound, &self.context.resolve(key))
    }

    fn dereferences_to_the_key(&mut self, borrow: &KeyBorrow) -> bool {
        let (KeyBorrow { key, span, .. }, query) = (borrow, borrow.query());
        self.lends_only_itself(key) && self.dereferences_to(query, key, *span)
    }

    fn lends_only_itself(&mut self, key: &Type) -> bool {
        !key.is_reference() && self.types_lent_by(key).is_empty()
    }

    fn dereferences_to(&mut self, holder: &Type, key: &Type, span: Span) -> bool {
        self.types_held_by(holder)
            .iter()
            .any(|held| self.unifies(held, key, span) || self.dereferences_to(held, key, span))
    }

    fn types_held_by(&mut self, holder: &Type) -> Vec<Type> {
        match holder {
            Type::Ref(_, held) | Type::Mut(_, held) => vec![held.as_ref().clone()],
            _ => self.types_lent_by(holder),
        }
    }

    fn unifies(&mut self, lent: &Type, query: &Type, span: Span) -> bool {
        !IntegerLiteralKeys::new(&*self.context).meet_a_float(lent, query)
            && self.context.unify(lent, query, span).is_ok()
    }

    fn borrow_of(&self, query: &Type) -> Bound {
        let binding = self
            .context
            .trait_at_path(BorrowTrait::PATH)
            .expect("the prelude defines borrow");
        Bound::with_argument(binding, query.clone())
    }

    fn settle_literals_beside_text(&mut self, borrow: &KeyBorrow) {
        let lent = ErasedText::of(Self::lent_key(&borrow.key, borrow.query()));
        let query = ErasedText::of(borrow.query());
        let _only_text_differs = self.unifies(&lent, &query, borrow.span);
    }

    fn refuse(&mut self, borrow: KeyBorrow) {
        if borrow.key.has_vars() {
            return self.context.defer_key_borrow(borrow);
        }
        let bound = self.borrow_of(borrow.query());
        self.context
            .report_missing_trait(&bound, &borrow.key, borrow.span);
    }
}
