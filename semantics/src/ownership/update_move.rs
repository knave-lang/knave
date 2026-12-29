use std::rc::Rc;

use super::map_field::MapField;
use super::update_fix::UpdateFix;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{Type, TypedExpr};

pub struct UpdateMove<'p> {
    pub names: Vec<Rc<str>>,
    pub owner: BindingId,
    pub types: Vec<Type>,
    pub base: &'p TypedExpr,
    pub span: Span,
    pub fix: UpdateFix,
    pub map: Option<MapField>,
}
