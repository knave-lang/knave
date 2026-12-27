use super::adjusted_argument::AdjustedArgument;
use super::argument_passing::PassedArgument;
use super::argument_rules::ArgumentRules;
use super::copied_out_of::CopiedOutOf;
use super::expression_walk::ExpressionWalk;
use super::holdings::{ChangedHoldings, Holdings};
use super::layer_changes::LayerChanges;
use super::lender::Lender;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::removed_references::RemovedReferences;

pub struct ArgumentValues<'w> {
    arguments: Vec<AdjustedArgument<'w>>,
    rules: &'w dyn ArgumentRules,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub held: Vec<Holdings>,
}

impl<'w> ArgumentValues<'w> {
    pub fn new(arguments: Vec<AdjustedArgument<'w>>, rules: &'w dyn ArgumentRules) -> Self {
        Self { arguments, rules }
    }

    pub fn evaluate(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> EvaluatedArguments {
        let mut evaluated = EvaluatedArguments {
            end: at,
            held: Vec::new(),
        };
        for argument in &self.arguments {
            let walked = if argument.passing().takes_the_place() {
                walk.place_root(argument.passed().value(), evaluated.end)
            } else {
                walk.expr(argument.passed().value(), evaluated.end)
            };
            evaluated.end = walked.end;
            evaluated.held.push(walked.held);
        }
        evaluated
    }

    pub fn held(&self, evaluated: Vec<Holdings>, changes: &mut LayerChanges<'_>) -> Vec<Holdings> {
        self.arguments
            .iter()
            .zip(evaluated)
            .map(|(argument, held)| {
                let evaluated = PassedArgument::new(argument.passed(), held, self.rules);
                let held = argument.passing().held(evaluated, changes);
                self.copied(argument, held, changes)
            })
            .collect()
    }

    pub fn marked_when_copied(
        &self,
        evaluated: Vec<Holdings>,
        changes: &mut LayerChanges<'_>,
    ) -> Vec<Holdings> {
        self.arguments
            .iter()
            .zip(evaluated)
            .map(|(argument, held)| {
                let left =
                    Self::after_removal(argument.passed().removed_references(), held, changes);
                argument.passed().marked_when_copied(left)
            })
            .collect()
    }

    fn after_removal(
        references: usize,
        held: Holdings,
        changes: &mut LayerChanges<'_>,
    ) -> Holdings {
        if references == 0 {
            held
        } else {
            ChangedHoldings::new(held, changes).by(RemovedReferences::of(references))
        }
    }

    fn copied(
        &self,
        argument: &AdjustedArgument<'w>,
        held: Holdings,
        changes: &mut LayerChanges<'_>,
    ) -> Holdings {
        match CopiedOutOf::possibly(argument.passed().copied_references()) {
            Some(copied) => self.rules.copied_out_of(copied, held, changes),
            None => held,
        }
    }

    pub fn pass(&self, held: Vec<Holdings>, lender: &mut Lender<'_, 'w>) -> Vec<PassedHoldings> {
        self.arguments
            .iter()
            .zip(held)
            .map(|(argument, held)| {
                let held = PassedArgument::new(argument.passed(), held, self.rules);
                let passed = argument.passing().pass(held, lender);
                lender.receive(&passed, argument.passed().value().span);
                passed
            })
            .collect()
    }
}
