use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::{ArmCoverage, TypedArm};

pub(in crate::types) trait MatchJudging {
    fn report_coverage(&mut self, matched: &Type, arms: &[TypedArm], span: Span) -> ArmCoverage;
}
