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
            argument_lifetime: OnceCell::new(),
        }
    }

    pub(super) fn naming(
        &self,
        param: BindingId,
        scope: LifetimeScope,
        lenders: &LenderLifetimes,
    ) -> LifetimeScope {
        match self.lifetime(param, lenders) {
            elided @ Some(_) => LifetimeScope { elided, ..scope },
            None => scope,
        }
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
