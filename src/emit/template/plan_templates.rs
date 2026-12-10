use std::rc::Rc;

use super::Template;
use super::judged_templates::JudgedTemplates;
use super::known_call_layouts::KnownCallLayouts;

#[derive(Default)]
pub struct PlanTemplates {
    judged: JudgedTemplates,
    call_layouts: KnownCallLayouts,
}

impl PlanTemplates {
    pub fn template(&self, text: &Rc<str>) -> Template {
        self.judged.template(text)
    }

    pub fn judged(&self) -> &JudgedTemplates {
        &self.judged
    }

    pub fn call_layouts(&self) -> &KnownCallLayouts {
        &self.call_layouts
    }
}
