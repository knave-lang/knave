use super::template_end::TemplateEnd;

#[derive(Default)]
pub struct TemplateStops {
    are_possible: bool,
}

impl TemplateStops {
    pub fn note(&mut self, text: &str) {
        self.are_possible = self.are_possible || TemplateEnd::may_stop(text);
    }

    pub fn are_possible(&self) -> bool {
        self.are_possible
    }
}
