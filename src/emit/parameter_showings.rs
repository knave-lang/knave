use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::fresh_lifetimes::FreshLifetimes;
use super::lender_lifetimes::LenderLifetimes;
use super::parameter_lifetimes::ParameterLifetimes;
use super::result_capture::ResultCapture;
use crate::core::BindingId;
use crate::types::{ParameterRole, Regions, TypedLambda};

pub(super) struct ParameterShowings<'f, 'c> {
    fresh: &'f Rc<FreshLifetimes>,
    function_lifetime: Option<&'f str>,
    capture: Option<&'f ResultCapture<'c>>,
    sharing_result: FxHashSet<BindingId>,
    sharing_argument: FxHashSet<BindingId>,
    rearranged: FxHashSet<BindingId>,
}

impl<'f, 'c> ParameterShowings<'f, 'c> {
    pub(super) fn new(fresh: &'f Rc<FreshLifetimes>, function_lifetime: Option<&'f str>) -> Self {
        Self {
            fresh,
            function_lifetime,
            capture: None,
            sharing_result: FxHashSet::default(),
            sharing_argument: FxHashSet::default(),
            rearranged: FxHashSet::default(),
        }
    }

    pub(super) fn with_capture(mut self, capture: Option<&'f ResultCapture<'c>>) -> Self {
        self.capture = capture;
        self
    }

    pub(super) fn sharing_result(mut self, parameters: &FxHashSet<BindingId>) -> Self {
        self.sharing_result.clone_from(parameters);
        self
    }

    pub(super) fn with_roles_in(mut self, regions: &Regions, lambda: &TypedLambda) -> Self {
        self.sharing_argument = regions.of(ParameterRole::SharesFunctionArgument, lambda);
        self.rearranged = regions.of(ParameterRole::Rearranged, lambda);
        self
    }

    pub(super) fn show_knowing_every_lifetime<Parameter>(
        &self,
        parameters: impl Iterator<Item = Parameter> + Clone,
        show: impl Fn(Parameter, &ParameterLifetimes, &LenderLifetimes) -> String,
    ) -> Vec<String> {
        let already_issued = self.fresh.issued_count();
        let shown = self.show_once(parameters.clone(), &show);
        if self.fresh.issued_count() == already_issued {
            return shown;
        }
        self.fresh.make_upcoming_from(already_issued);
        self.show_once(parameters, &show)
    }

    fn show_once<Parameter>(
        &self,
        parameters: impl Iterator<Item = Parameter>,
        show: &impl Fn(Parameter, &ParameterLifetimes, &LenderLifetimes) -> String,
    ) -> Vec<String> {
        let lender_lifetimes = LenderLifetimes::new(
            Rc::clone(self.fresh),
            self.function_lifetime.map(str::to_string),
        );
        let parameter_lifetimes =
            ParameterLifetimes::new(self.capture, &self.sharing_result, &self.sharing_argument)
                .naming_rearranged(&self.rearranged);
        parameters
            .map(|parameter| show(parameter, &parameter_lifetimes, &lender_lifetimes))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{FreshLifetimes, ParameterShowings};

    #[test]
    fn a_parameter_knows_the_lifetime_that_a_later_parameter_issues() {
        let fresh = Rc::new(FreshLifetimes::new(Vec::new()));
        let shown = ParameterShowings::new(&fresh, None).show_knowing_every_lifetime(
            ["binder", "lender"].into_iter(),
            |parameter, _, lender_lifetimes| match parameter {
                "lender" => lender_lifetimes.own(),
                _ => FreshLifetimes::unused_name(&fresh.taken()),
            },
        );
        assert_eq!(shown, ["'b", "'a"]);
    }

    #[test]
    fn a_lifetime_that_lenders_share_is_issued_in_the_last_showing() {
        let fresh = Rc::new(FreshLifetimes::new(Vec::new()));
        let shown = ParameterShowings::new(&fresh, None)
            .show_knowing_every_lifetime(0..2, |_, _, lender_lifetimes| lender_lifetimes.shared());
        assert_eq!(shown, ["'a", "'a"]);
        assert_eq!(fresh.issued(), ["'a"]);
    }
}
