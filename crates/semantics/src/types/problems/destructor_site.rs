use crate::source::Span;

pub struct DestructorSite<'n> {
    pub trait_name: &'n str,
    pub type_name: String,
    pub span: Span,
}
