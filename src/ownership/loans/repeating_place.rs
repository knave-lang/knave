use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::core::BindingId;

#[derive(Clone)]
pub enum RepeatingPlace {
    ClosureBody(Rc<FxHashSet<BindingId>>),
    TemplateArgument(Rc<FxHashSet<BindingId>>),
}

impl RepeatingPlace {
    pub fn binds(&self, local: BindingId) -> bool {
        match self {
            Self::ClosureBody(bound) | Self::TemplateArgument(bound) => bound.contains(&local),
        }
    }
}
