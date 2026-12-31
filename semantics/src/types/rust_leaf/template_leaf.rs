use std::ops::Deref;
use std::rc::Rc;

use crate::core::RustTemplate;

#[derive(Clone, Debug)]
pub struct TemplateLeaf {
    template: Rc<RustTemplate>,
    is_owner_block: bool,
}

impl TemplateLeaf {
    pub(super) fn owner_block(template: Rc<RustTemplate>) -> Self {
        Self {
            template,
            is_owner_block: true,
        }
    }

    pub fn is_owner_block(&self) -> bool {
        self.is_owner_block
    }
}

impl From<Rc<RustTemplate>> for TemplateLeaf {
    fn from(template: Rc<RustTemplate>) -> Self {
        Self {
            template,
            is_owner_block: false,
        }
    }
}

impl Deref for TemplateLeaf {
    type Target = Rc<RustTemplate>;

    fn deref(&self) -> &Rc<RustTemplate> {
        &self.template
    }
}
