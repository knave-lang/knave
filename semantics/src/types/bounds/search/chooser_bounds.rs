use rustc_hash::FxHashMap;

use super::bound_search::BoundSearch;
use super::meetable_bounds::MeetableBounds;
use super::open_call::OpenCall;
use crate::source::Span;
use crate::types::declarations::Declarations;
use crate::types::obligations::Selection;
use crate::types::ty::{Bound, GenericId, Scheme, Type};

pub(in crate::types) struct ChooserBounds<'c> {
    declarations: &'c Declarations,
    open: Type,
}

impl<'c> ChooserBounds<'c> {
    pub(in crate::types) fn new(declarations: &'c Declarations, open: Type) -> Self {
        Self { declarations, open }
    }

    pub(in crate::types) fn unmet<'s>(
        &self,
        scheme: &'s Scheme,
        target: &Type,
        clause: Span,
    ) -> Option<&'s Bound> {
        let unmeetable = self.unmeetable(scheme, target, clause)?;
        if unmeetable.is_empty() {
            return None;
        }
        (unmeetable.iter().copied())
            .find(|bound| !Self::outlives_a_call(scheme, bound))
            .or_else(|| {
                let calls = self.finished_calls(scheme, target, clause)?;
                Self::refused_by_each_call(&calls, &unmeetable)
            })
    }

    fn unmeetable<'s>(
        &self,
        scheme: &'s Scheme,
        target: &Type,
        clause: Span,
    ) -> Option<Vec<&'s Bound>> {
        let chooser = scheme.clause_chooser()?;
        let mut meetable = MeetableBounds::new(self.declarations, clause);
        let mut call = meetable.opened(&scheme.params);
        call.insert(chooser.id, target.clone());
        let unmeetable = (chooser.bounds.iter())
            .filter(|bound| !meetable.may_meet(&bound.substituted(&call), target))
            .collect();
        Some(unmeetable)
    }

    fn outlives_a_call(scheme: &Scheme, bound: &Bound) -> bool {
        let Some(argument) = &bound.argument else {
            return false;
        };
        (scheme.params.iter())
            .any(|param| argument.mentions(param.id) && !scheme.body.mentions(param.id))
    }

    fn finished_calls(
        &self,
        scheme: &Scheme,
        target: &Type,
        clause: Span,
    ) -> Option<Vec<OpenCall<'c>>> {
        let chooser = scheme.clause_chooser()?;
        let calls = (0..=OpenCall::DEFERRING_PASSES_OF_A_COMPONENT)
            .map(|deferring_passes| {
                OpenCall::new(self.declarations, scheme, clause)
                    .choosing(chooser, target)
                    .finished_after(deferring_passes)
            })
            .collect();
        Some(calls)
    }

    fn refused_by_each_call<'s>(
        calls: &[OpenCall<'c>],
        unmeetable: &[&'s Bound],
    ) -> Option<&'s Bound> {
        if calls.iter().any(OpenCall::is_accepted) {
            return None;
        }
        calls
            .iter()
            .find_map(|call| (unmeetable.iter().copied()).find(|bound| call.refuses(bound)))
    }

    pub(in crate::types) fn settled_parameters(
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

    fn settled_argument(&self, bound: &Bound, target: &Type) -> Option<Type> {
        let open = Bound {
            argument: Some(self.open.clone()),
            ..bound.clone()
        };
        let traits = &self.declarations.traits().table;
        match traits.rows(bound.binding).settle_lone_row(&open, target)? {
            Selection::Implemented { argument, .. } => argument,
            Selection::Undecided | Selection::Missing => None,
        }
    }
}
