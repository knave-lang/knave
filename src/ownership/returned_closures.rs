use super::lambda_nesting::LambdaNesting;
use super::later_change_reads::LaterChangeReads;
use super::loans::CaptureUse;
use super::returning::Returning;
use crate::core::ReferenceKind;
use crate::types::{ReturnedValues, TypedExpr, TypedLambda, TypedProgram};

pub struct ClosuresReturnedBy<'p> {
    pub returning: Returning<'p>,
    pub closures: Vec<&'p TypedExpr>,
}

pub struct ReturnedClosures<'p> {
    nesting: LambdaNesting<'p>,
    each: Vec<ClosuresReturnedBy<'p>>,
}

impl<'p> ReturnedClosures<'p> {
    pub fn in_program(program: &'p TypedProgram) -> Self {
        let nesting = LambdaNesting::of(program);
        let escaping = EscapingClosures::new(program);
        let each = nesting
            .lambdas()
            .map(|returning| ClosuresReturnedBy {
                closures: escaping.from(returning.lambda()),
                returning,
            })
            .filter(|returned| !returned.closures.is_empty())
            .collect();
        Self { nesting, each }
    }

    pub fn nesting(&self) -> &LambdaNesting<'p> {
        &self.nesting
    }

    pub fn iter(&self) -> impl Iterator<Item = &ClosuresReturnedBy<'p>> {
        self.each.iter()
    }
}

struct EscapingClosures<'p> {
    program: &'p TypedProgram,
    known: ReturnedValues<'p>,
    possible: ReturnedValues<'p>,
}

impl<'p> EscapingClosures<'p> {
    fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            known: ReturnedValues::new(program),
            possible: ReturnedValues::through_opaque_values(program),
        }
    }

    fn from(&self, returning: &'p TypedLambda) -> Vec<&'p TypedExpr> {
        let mut closures = self.possible.closures(returning);
        if !closures.is_empty() {
            let known = self.known.closures(returning);
            closures.retain(|closure| {
                Self::include(&known, closure) || !self.shares_a_change(returning, closure)
            });
        }
        closures
    }

    fn include(known: &[&TypedExpr], closure: &TypedExpr) -> bool {
        known.iter().any(|value| std::ptr::eq(*value, closure))
    }

    fn shares_a_change(&self, returning: &TypedLambda, closure: &TypedExpr) -> bool {
        closure.lambda_value().is_some_and(|lambda| {
            LaterChangeReads::of(returning)
                .reads_a_capture_of(lambda, closure.span, |captured| self.is_changed(captured))
        })
    }

    fn is_changed(&self, captured: &CaptureUse) -> bool {
        let modes = &self.program.ownership.parameter_modes;
        captured.kind == ReferenceKind::Mutable || modes.changes(captured.place.root())
    }
}
