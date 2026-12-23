use super::moved_value_problems::CopyBound;
use super::part_borrow::PartBorrow;
use crate::source::Span;

pub struct BoundPart<'n> {
    pub name: &'n str,
    pub owner: &'n str,
    pub span: Span,
    pub written_match: Option<Span>,
    pub borrow: PartBorrow,
    pub copy_bounds: &'n [CopyBound<'n>],
}
