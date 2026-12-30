use crate::core::BindingId;
use crate::scope::Scope;
use crate::source::Span;
use crate::types::ty::Type;

#[derive(Clone, Debug)]
pub struct TypedBinder {
    pub binding: BindingId,
    pub ty: Type,
    pub span: Span,
    pub annotated: bool,
    pub names_its_type: bool,
    pub written_view: bool,
    pub bound_by: Option<Scope>,
}
