use super::template_point::TemplatePoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BodyShape {
    Block { start: TemplatePoint },
    Expression { end: TemplatePoint },
    ContinuedBlock { end: TemplatePoint },
    LetLoop { end: TemplatePoint },
    LetGuard,
}
