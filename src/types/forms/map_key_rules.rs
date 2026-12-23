use super::integer_literal_keys::IntegerLiteralKeys;
use super::{
    DeferredKeyBorrows, LiteralKinds, MissingTraitReports, OpenUnknowns, PlainTypeDisplays,
    ReferentCollections, TraitSatisfaction, TypeUnification, UnknownResolution, Unknowns,
};
use crate::core::{BorrowTrait, EqualityTrait, HashTrait, OrderTrait};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::collection_kind::CollectionKind;
use crate::types::erased_text::ErasedText;
use crate::types::key_borrow::KeyBorrow;
use crate::types::problems::{MismatchContext, TypeProblems};
use crate::types::ty::{Bound, Type};
use crate::types::typed::TypedExpr;

pub(in crate::types) struct MapKeyRules<'c, C> {
    context: &'c mut C,
}

impl<'c, C> MapKeyRules<'c, C>
where
    C: UnknownResolution
        + ReferentCollections
        + PlainTypeDisplays
        + TraitSatisfaction
        + MissingTraitReports
        + OpenUnknowns
        + LiteralKinds
        + TypeUnification
        + Unknowns
        + DeferredKeyBorrows,
{
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(in crate::types) fn map_collection(
        &self,
        value: &TypedExpr,
    ) -> Result<Collection, Diagnostic> {
        let resolved = self.context.resolve(&value.ty);
        self.context
            .collection_of_referent(&resolved)
            .filter(Collection::is_map)
            .ok_or_else(|| {
                TypeProblems::mismatch(
                    "a map",
                    &self.context.show(&resolved),
                    value.span,
                    MismatchContext::Plain,
                )
            })
    }

    pub(in crate::types) fn check_map_key(&mut self, collection: &Collection, span: Span) {
        let paths: &[&str] = if collection.kind() == CollectionKind::SortedMap {
            &[OrderTrait::PATH]
        } else {
            &[HashTrait::PATH, EqualityTrait::PATH]
        };
        let key = self.context.resolve(collection.key());
        if key.is_unknown() {
            return;
        }
        for path in paths {
            let binding = self
                .context
                .trait_at_path(path)
                .expect("the prelude defines the map key traits");
            let bound = Bound::plain(binding);
            if !self.context.satisfies(&bound, &key) {
                self.context.report_missing_trait(&bound, &key, span);
            }
        }
    }

    pub(in crate::types) fn check_borrow(&mut self, borrow: &KeyBorrow) {
        let key = self.context.resolve(&borrow.key);
        let argument = self.context.resolve(&borrow.argument);
        let resolved = KeyBorrow {
            key,
            argument,
            span: borrow.span,
        };
        if self.waits_for_a_type(&resolved) {
            self.context.defer_key_borrow(resolved);
        } else if !self.is_borrowed(&resolved) {
            self.settle_literals_beside_text(&resolved);
            self.refuse(resolved);
        }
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
