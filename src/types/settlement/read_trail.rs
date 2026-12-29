use std::rc::Rc;

use crate::types::ty::GenericId;

#[derive(Clone, Default)]
pub(super) struct ReadTrail {
    last: Option<Rc<TrailStep>>,
}

struct TrailStep {
    parameter: GenericId,
    earlier: ReadTrail,
}

impl ReadTrail {
    pub(super) fn then_through(&self, parameter: GenericId) -> Self {
        let step = TrailStep {
            parameter,
            earlier: self.clone(),
        };
        Self {
            last: Some(Rc::new(step)),
        }
    }

    pub(super) fn passes_through(&self, parameter: GenericId) -> bool {
        let earlier = |step: &Rc<TrailStep>| step.earlier.last.clone();
        std::iter::successors(self.last.clone(), earlier).any(|step| step.parameter == parameter)
    }
}
