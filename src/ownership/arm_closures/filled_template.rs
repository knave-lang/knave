use super::emitted_argument::Emission;
use crate::core::{ParsedTemplate, PlaceholderOrder, TemplateCode};

pub struct FilledTemplate<'t> {
    code: TemplateCode<'t>,
    order: PlaceholderOrder,
}

impl<'t> FilledTemplate<'t> {
    pub fn new(template: &'t ParsedTemplate) -> Self {
        Self {
            code: TemplateCode::of(template),
            order: PlaceholderOrder::of(template),
        }
    }

    pub fn emission_of(&self, argument: usize) -> Emission {
        if self.code.surely_writes(argument) {
            Emission::Certain
        } else if self.order.holds(argument) || self.order.repeats_or_reorders_arguments() {
            Emission::Possible
        } else {
            Emission::LeftOut
        }
    }
}
