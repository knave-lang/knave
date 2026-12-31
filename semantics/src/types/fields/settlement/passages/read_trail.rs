use std::rc::Rc;

use crate::types::ty::GenericId;

#[derive(Clone, Default)]
pub(in crate::types::fields::settlement) struct ReadTrail {
    last: Option<Rc<TrailStep>>,
}

struct TrailStep {
    parameter: GenericId,
    earlier: ReadTrail,
}

impl ReadTrail {
    pub(in crate::types::fields::settlement) fn then_through(&self, parameter: GenericId) -> Self {
        let step = TrailStep {
            parameter,
            earlier: self.clone(),
        };
        Self {
            last: Some(Rc::new(step)),
        }
    }

    pub(in crate::types::fields::settlement) fn passes_through(
        &self,
        parameter: GenericId,
    ) -> bool {
        let earlier = |step: &Rc<TrailStep>| step.earlier.last.clone();
        std::iter::successors(self.last.clone(), earlier).any(|step| step.parameter == parameter)
    }
}
