use crate::source::Span;
use crate::types::arm_coverage::ArmCoverage;
use crate::types::ty::Type;
use crate::types::typed::TypedArm;

pub(in crate::types) trait MatchJudging {
    fn report_coverage(&mut self, matched: &Type, arms: &[TypedArm], span: Span) -> ArmCoverage;
}
