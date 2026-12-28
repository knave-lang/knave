use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::closure_report::ClosureReport;
use super::given_kinds::GivenKinds;
use crate::core::BindingId;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLambda};

#[derive(Default)]
pub(in crate::ownership) struct NestedReports {
    reports: FxHashMap<LambdaAddress, ClosureReport>,
}

impl NestedReports {
    pub(in crate::ownership) fn record(&mut self, lambda: &TypedLambda, report: ClosureReport) {
        self.reports.insert(LambdaAddress::of(lambda), report);
    }

    pub(in crate::ownership) fn get(&self, lambda: &TypedLambda) -> Option<&ClosureReport> {
        self.reports.get(&LambdaAddress::of(lambda))
    }

    pub(in crate::ownership) fn patch(&self, closure: &mut TypedExpr, report: &ClosureReport) {
        if let TypedExprKind::Fn(lambda) = &mut closure.kind {
            let lambda = Rc::make_mut(lambda);
            report.write_to(lambda);
            if let Type::Function(kind, _, _) = &mut closure.ty {
                *kind = lambda.kind;
            }
            for child in lambda.body.expressions_mut() {
                self.patch_nested(child);
            }
        }
    }

    fn patch_nested(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            let report = (self.get(lambda))
                .expect("the scan of a lambda records the report of each lambda inside it");
            self.patch(expr, report);
            return;
        }
        for child in expr.children_mut() {
            self.patch_nested(child);
        }
    }

    pub(in crate::ownership) fn forget(&mut self) {
        self.reports.clear();
    }

    pub(super) fn kinds(&self, lambda: &TypedLambda) -> GivenKinds {
        self.get(lambda).map_or_else(
            || {
                GivenKinds::new(lambda.kind, lambda.facts.kind_when_taken)
                    .taking(lambda.facts.taken_captures)
            },
            ClosureReport::kinds,
        )
    }

    pub(super) fn capture(&self, lambda: &TypedLambda) -> Option<BindingId> {
        match self.get(lambda) {
            Some(report) => report.capture(),
            None => lambda.facts.capture_behind(lambda.kind),
        }
    }
}
