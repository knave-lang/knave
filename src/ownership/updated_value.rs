use super::map_field::MapField;
use super::moved_value_problems::CopyBound;
use super::taken_fields::TakenFields;
use super::update_fix::UpdateFix;
use crate::source::Span;

pub struct UpdatedValue<'n> {
    pub taken: &'n [TakenFields<'n>],
    pub span: Span,
    pub fix: &'n UpdateFix,
    pub map: Option<&'n MapField>,
    pub copy_bounds: &'n [CopyBound<'n>],
}
