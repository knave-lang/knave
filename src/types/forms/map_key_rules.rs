use super::{
    MapKeys, MissingTraitReports, PlainTypeDisplays, ReferentCollections, TraitSatisfaction,
    UnknownResolution,
};
use crate::core::{EqualityTrait, HashTrait, OrderTrait};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::collection_kind::CollectionKind;
use crate::types::problems::{MismatchContext, TypeProblems};
use crate::types::sources::FormContext;
use crate::types::ty::Bound;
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
        + MissingTraitReports,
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
}

impl<C: FormContext> MapKeys for C {
    fn require_map_key(&mut self, map: &Collection, span: Span) {
        MapKeyRules::new(self).check_map_key(map, span);
    }
}
