use crate::core::{ParsedTemplate, PlaceholderOrder, TypingOrder};

pub struct ArgumentOrder<'t> {
    template: &'t ParsedTemplate,
}

impl<'t> ArgumentOrder<'t> {
    pub(super) fn new(template: &'t ParsedTemplate) -> Self {
        Self { template }
    }

    pub fn binds_arguments(&self, places: &[bool]) -> bool {
        PlaceholderOrder::of(self.template).repeats_or_reorders_arguments()
            && !places.iter().any(|place| *place)
    }

    pub fn of_typing(&self, is_closure: impl Fn(usize) -> bool) -> Vec<usize> {
        TypingOrder::of(self.template, &is_closure)
    }
}
