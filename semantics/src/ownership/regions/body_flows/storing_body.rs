use rustc_hash::FxHashSet;

use super::BodyFlows;
use crate::core::BindingId;
use crate::ownership::regions::lambda_flows::LambdaFlows;
use crate::ownership::regions::region_rules::RegionRules;
use crate::ownership::regions::store_sites::{StoreSite, StoreSites};
use crate::types::TypedLambda;

pub(in crate::ownership::regions) struct StoringBody<'b, 'r> {
    lambda: &'b TypedLambda,
    body: &'b mut BodyFlows<'r>,
}

impl<'b, 'r> StoringBody<'b, 'r> {
    pub(in crate::ownership::regions) fn new(
        lambda: &'b TypedLambda,
        body: &'b mut BodyFlows<'r>,
    ) -> Self {
        Self { lambda, body }
    }

    pub(in crate::ownership::regions) fn analysed(
        rules: &'r dyn RegionRules,
        lambda: &'b TypedLambda,
    ) -> LambdaFlows {
        let mut body = BodyFlows::new(rules, lambda, None);
        let flows = StoringBody::new(lambda, &mut body).flows();
        body.separating_higher_ranked(flows, lambda)
    }

    pub(in crate::ownership::regions) fn flows(&mut self) -> FxHashSet<BindingId> {
        let flows = self.body.block(&self.lambda.body);
        if !self.returns_a_borrow() {
            return flows;
        }
        let sites = self.sites_held_by_the_body();
        if sites.is_empty() {
            return flows;
        }
        while self.any_store_adds_a_source(&sites) {
            self.body.block(&self.lambda.body);
        }
        self.body.block(&self.lambda.body)
    }

    fn returns_a_borrow(&self) -> bool {
        (self.lambda.body.tail()).is_some_and(|result| self.body.rules.carries_borrow(&result.ty))
    }

    fn sites_held_by_the_body(&self) -> Vec<StoreSite<'b>> {
        let mut sites = StoreSites::of(self.body.rules, self.lambda);
        sites.retain(|site| site.target.is_held_by_the_body());
        sites
    }

    fn any_store_adds_a_source(&mut self, sites: &[StoreSite]) -> bool {
        let mut added = false;
        for site in sites {
            added |= self.adds_a_source(site);
        }
        added
    }

    fn adds_a_source(&mut self, site: &StoreSite) -> bool {
        let Some(root) = site.target.root() else {
            return false;
        };
        let sources = self.body.bound(site.value);
        let known = self.body.stored.entry(root).or_default();
        let known_before = known.len();
        known.extend(sources);
        known.len() > known_before
    }
}
