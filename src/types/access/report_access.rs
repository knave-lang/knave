use rustc_hash::FxHashSet;

use super::{BindingAccess, DeclarationAccess, SubstitutionAccess};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::arm_coverage::ArmCoverage;
use crate::types::coverage::{ConstructorCatalog, MatchCoverage, WitnessText};
use crate::types::expectation::Expectation;
use crate::types::forms::{MatchJudging, RecursiveTryWarnings, TypeFitting};
use crate::types::peeling::ReferencePeeling;
use crate::types::reports::RecursiveTryWarning;
use crate::types::reports::Reports;
use crate::types::ty::Type;
use crate::types::typed::{TypedArm, TypedExpr};
use crate::types::variant_payloads::VariantPayloads;

pub(in crate::types) trait ReportAccess {
    fn reports(&self) -> &Reports;
    fn reports_mut(&mut self) -> &mut Reports;
    fn recursive_try_warning(&mut self) -> (RecursiveTryWarning<'_>, &mut FxHashSet<BindingId>);
}

impl<C: ReportAccess> RecursiveTryWarnings for C {
    fn report_unknown_recursive_try(
        &mut self,
        value: &TypedExpr,
        span: Span,
    ) -> Option<Result<(), Diagnostic>> {
        let (warning, reported_groups) = self.recursive_try_warning();
        warning.report_once(value, span, reported_groups)
    }
}

impl<C: ReportAccess + SubstitutionAccess> TypeFitting for C {
    fn fit(
        &mut self,
        expectation: Expectation,
        found: &Type,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let fitted = self.unification().expect(expectation, found, span);
        match fitted {
            Err(_) if self.reports().recovery.passes_over_errors() => Ok(()),
            judged => judged,
        }
    }
}

impl<C> MatchJudging for C
where
    C: ReportAccess + BindingAccess + DeclarationAccess + SubstitutionAccess,
{
    fn report_coverage(&mut self, matched: &Type, arms: &[TypedArm], span: Span) -> ArmCoverage {
        let types = self.declarations().types();
        let peeling = ReferencePeeling::new(self.unifier());
        let catalog = ConstructorCatalog::new(peeling, types, VariantPayloads::new(types));
        let text = WitnessText::new(self.bindings(), &types.enums);
        let verdict = MatchCoverage::new(self.bindings(), catalog, text).judge(matched, arms);
        let reports = self.reports_mut();
        verdict.report(span, &mut reports.diagnostics, &mut reports.warnings);
        verdict.arm_coverage()
    }
}
