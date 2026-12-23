use crate::source::Span;

pub struct DestructorSite<'n> {
    pub trait_name: &'n str,
    pub type_name: &'n str,
    pub span: Span,
}
