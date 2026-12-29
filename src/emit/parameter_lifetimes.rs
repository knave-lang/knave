use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::lender_lifetimes::LenderLifetimes;
use super::result_capture::ResultCapture;
use super::types::LifetimeScope;
use crate::core::BindingId;

pub(super) struct ParameterLifetimes<'f, 'c> {
    capture: Option<&'f ResultCapture<'c>>,
    sharing_result: &'f FxHashSet<BindingId>,
    sharing_argument: &'f FxHashSet<BindingId>,
    rearranged: FxHashSet<BindingId>,
    argument_lifetime: OnceCell<String>,
}

impl<'f, 'c> ParameterLifetimes<'f, 'c> {
    pub(super) fn new(
        capture: Option<&'f ResultCapture<'c>>,
        sharing_result: &'f FxHashSet<BindingId>,
        sharing_argument: &'f FxHashSet<BindingId>,
    ) -> Self {
        Self {
            capture,
            sharing_result,
            sharing_argument,
            rearranged: FxHashSet::default(),
            argument_lifetime: OnceCell::new(),
        }
    }

    pub(super) fn naming_rearranged(mut self, parameters: &FxHashSet<BindingId>) -> Self {
        self.rearranged.clone_from(parameters);
        self
    }

    pub(super) fn naming(
        &self,
        param: BindingId,
        scope: LifetimeScope,
        lenders: &LenderLifetimes,
    ) -> LifetimeScope {
        match self.lifetime(param, lenders) {
            Some(lifetime) => scope.with_elided(Some(lifetime)),
            None if self.leaves_rearranged_parts_apart(param, &scope) => {
                scope.with_elided(Some(lenders.own()))
            }
            None => scope,
        }
    }

    fn leaves_rearranged_parts_apart(&self, param: BindingId, scope: &LifetimeScope) -> bool {
        self.rearranged.contains(&param) && scope.elided().is_none()
    }

    fn lifetime(&self, param: BindingId, lenders: &LenderLifetimes) -> Option<String> {
        if self.sharing_argument.contains(&param) {
            return Some(self.argument_lifetime(lenders));
        }
        self.capture
            .filter(|_| !self.sharing_result.contains(&param))
            .and_then(|capture| capture.lender_lifetime(param, lenders))
    }

    fn argument_lifetime(&self, lenders: &LenderLifetimes) -> String {
        if self.sharing_argument.is_disjoint(self.sharing_result) {
            self.argument_lifetime.get_or_init(|| lenders.own()).clone()
        } else {
            lenders.shared()
        }
    }
}
