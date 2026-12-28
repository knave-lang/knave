use super::loan_place::LoanPlace;
use super::value_target::ValueTarget;
use crate::core::ReferenceKind;
use crate::ownership::captured_extent::CapturedExtent;
use crate::types::TypedExpr;

pub struct CaptureUse<'l> {
    pub place: LoanPlace,
    pub kind: ReferenceKind,
    pub read: &'l TypedExpr,
    pub extent: CapturedExtent<'l>,
    pub target: ValueTarget<'l>,
}
