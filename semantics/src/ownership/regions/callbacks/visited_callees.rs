use crate::core::BindingId;
use crate::ownership::regions::callee_parameters::CalleeParameters;
use crate::ownership::regions::region_rules::RegionRules;

pub struct VisitedCallees<'r> {
    rules: &'r dyn RegionRules,
    earliest_reached: Option<usize>,
}

impl<'r> VisitedCallees<'r> {
    pub fn new(rules: &'r dyn RegionRules, order: Option<usize>) -> Self {
        Self {
            rules,
            earliest_reached: order,
        }
    }

    pub fn rules(&self) -> &'r dyn RegionRules {
        self.rules
    }

    pub fn earliest_reached(&self) -> Option<usize> {
        self.earliest_reached
    }

    pub fn parameters_of(&mut self, callee: BindingId) -> CalleeParameters {
        let visit = self.rules.callee_visit(callee);
        self.earliest_reached = (self.earliest_reached.into_iter())
            .chain(visit.earliest_reached)
            .min();
        visit.parameters
    }
}
