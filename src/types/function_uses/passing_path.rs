use std::rc::Rc;

use super::passing_step::PassingStep;

struct PassingLink {
    earlier: PassingPath,
    step: PassingStep,
}

#[derive(Clone, Default)]
pub(in crate::types) struct PassingPath {
    last: Option<Rc<PassingLink>>,
}

impl PassingPath {
    pub(super) fn followed_by(&self, step: PassingStep) -> Self {
        let link = PassingLink {
            earlier: self.clone(),
            step,
        };
        Self {
            last: Some(Rc::new(link)),
        }
    }

    pub(super) fn last(&self) -> Option<&PassingStep> {
        self.last.as_ref().map(|link| &link.step)
    }

    pub(in crate::types) fn steps(&self) -> Vec<&PassingStep> {
        let links =
            std::iter::successors(self.last.as_deref(), |link| link.earlier.last.as_deref());
        let mut steps: Vec<&PassingStep> = links.map(|link| &link.step).collect();
        steps.reverse();
        steps
    }
}
