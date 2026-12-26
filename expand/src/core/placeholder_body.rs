use super::template_point::TemplatePoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PlaceholderBody {
    pub start: TemplatePoint,
    pub unbraced_end: Option<TemplatePoint>,
    pub assigns_again: bool,
}

impl PlaceholderBody {
    pub fn is_deferred(&self) -> bool {
        self.assigns_again || self.start != TemplatePoint::default()
    }
}
