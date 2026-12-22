use rustc_hash::FxHashMap;

use super::declarations::Declarations;
use super::meetable_bounds::MeetableBounds;
use super::obligations::Selection;
use super::traits::TraitTable;
use super::ty::{Bound, GenericId, Scheme, Type};
use crate::source::Span;

pub(super) struct ChooserBounds<'c> {
    declarations: &'c Declarations,
    open: Type,
}

impl<'c> ChooserBounds<'c> {
    pub(super) fn new(declarations: &'c Declarations, open: Type) -> Self {
        Self { declarations, open }
    }

    pub(super) fn unmet<'s>(
        &self,
        scheme: &'s Scheme,
        target: &Type,
        clause: Span,
    ) -> Option<&'s Bound> {
        let chooser = scheme.clause_chooser()?;
        let mut meetable = MeetableBounds::new(self.declarations, clause);
        let mut call = meetable.opened(&scheme.params);
        call.insert(chooser.id, target.clone());
        chooser
            .bounds
            .iter()
            .find(|bound| !meetable.may_meet(&bound.substituted(&call), target))
    }

    pub(super) fn settled_parameters(
        &self,
        scheme: &Scheme,
        target: &Type,
    ) -> Option<FxHashMap<GenericId, Type>> {
        let chooser = scheme.clause_chooser()?;
        let mut settled = FxHashMap::default();
        settled.insert(chooser.id, target.clone());
        for bound in &chooser.bounds {
            if let Some(Type::Generic(other)) = bound.argument
                && let Some(argument) = self.settled_argument(bound, target)
            {
                settled.insert(other, argument);
            }
        }
        Some(settled)
    }

    pub(super) fn traits(&self) -> &'c TraitTable {
        &self.declarations.traits().table
    }

    fn settled_argument(&self, bound: &Bound, target: &Type) -> Option<Type> {
        let open = Bound {
            argument: Some(self.open.clone()),
            ..bound.clone()
        };
        match self
            .traits()
            .rows(bound.binding)
            .settle_lone_row(&open, target)?
        {
            Selection::Implemented { argument, .. } => argument,
            Selection::Undecided | Selection::Missing => None,
        }
    }
}
