use crate::source::Span;

pub struct TraitNeededByBody<'n> {
    pub name: &'n str,
    pub span: Option<Span>,
}
