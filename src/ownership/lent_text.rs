use super::lent_text_origin::LentTextOrigin;
use super::owning_parameter::OwningParameter;
use crate::source::Span;

pub struct LentText<'n> {
    pub span: Span,
    pub origin: LentTextOrigin<'n>,
    pub owner: Option<OwningParameter<'n>>,
    pub is_taken_by_view: bool,
}
