use std::rc::Rc;

use crate::core::{BindingId, Literal, Pattern};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::arm_coverage::ArmCoverage;
use crate::types::checker::TypeChecker;
use crate::types::forms::{
    MatchJudging, PatternLowering, SmallCopies, TypeArguments, VariantOwners,
};
use crate::types::literal_kind::LiteralKind;
use crate::types::ty::Type;
use crate::types::typed::{TypedArm, TypedPattern};
use crate::types::written_number::WrittenNumber;

impl PatternLowering for TypeChecker {
    fn lower_pattern(
        &mut self,
        pattern: &Pattern,
        matched: &Type,
    ) -> Result<TypedPattern, Diagnostic> {
        let lowered = self
            .pattern_typing()
            .lower_pattern(pattern, matched, None)?;
        for (literal, ty) in lowered.literals() {
            if let Literal::Number(number) = literal {
                let number = WrittenNumber {
                    kind: LiteralKind::of(number.value()),
                    span: pattern.span,
                };
                (self.generics.literals_mut()).record_number(ty, number);
            }
        }
        Ok(lowered)
    }
}

impl MatchJudging for TypeChecker {
    fn report_coverage(&mut self, matched: &Type, arms: &[TypedArm], span: Span) -> ArmCoverage {
        let verdict = self.match_coverage().judge(matched, arms);
        verdict.report(
            span,
            &mut self.reports.diagnostics,
            &mut self.reports.warnings,
        );
        verdict.arm_coverage()
    }
}

impl SmallCopies for TypeChecker {
    fn is_small_copy(&self, value: &Type) -> bool {
        self.copy_rules().is_small_copy(value)
    }
}

impl TypeArguments for TypeChecker {
    fn fresh_arguments(&mut self, owner: BindingId) -> Vec<Type> {
        TypeChecker::fresh_arguments(self, owner)
    }
}

impl VariantOwners for TypeChecker {
    fn variant_owner(&mut self, variant: BindingId) -> BindingId {
        self.variant_candidates().variant_info(variant).owner
    }

    fn variant_name(&mut self, variant: BindingId) -> Rc<str> {
        self.variant_candidates().variant_name(variant).into()
    }
}
