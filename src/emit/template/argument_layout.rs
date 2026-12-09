use std::rc::Rc;

use super::Template;
use crate::core::DeferredPlaceholders;

#[derive(Clone)]
pub struct ArgumentLayout {
    binds_arguments: bool,
    deferred: Rc<[usize]>,
}

impl ArgumentLayout {
    const NO_PLACES: &'static [bool] = &[];

    pub fn of(template: &Template) -> Self {
        Self {
            binds_arguments: template.binds_arguments(Self::NO_PLACES),
            deferred: DeferredPlaceholders::of(template.parsed.pieces()).into(),
        }
    }

    pub fn binds_arguments(&self) -> bool {
        self.binds_arguments
    }

    pub fn deferred(&self) -> &[usize] {
        &self.deferred
    }
}
