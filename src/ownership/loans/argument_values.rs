use super::adjusted_argument::AdjustedArgument;
use super::argument_passing::PassedArgument;
use super::argument_rules::ArgumentRules;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::lender::Lender;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;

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
            let walked = if argument.passing.takes_the_place() {
                walk.place_root(argument.passed.value, evaluated.end)
            } else {
                walk.expr(argument.passed.value, evaluated.end)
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
                let evaluated = PassedArgument::new(argument.passed, held, self.rules);
                let held = argument.passing.held(evaluated, changes);
                self.copied(argument, held, changes)
            })
            .collect()
    }

    fn copied(
        &self,
        argument: &AdjustedArgument<'w>,
        held: Holdings,
        changes: &mut LayerChanges<'_>,
    ) -> Holdings {
        if !argument.passed.may_copy_a_reference() {
            return held;
        }
        let references = argument.passed.copied_references.unwrap_or_default();
        self.rules.copied_out_of(references, held, changes)
    }

    pub fn pass(&self, held: Vec<Holdings>, lender: &mut Lender<'_, 'w>) -> Vec<PassedHoldings> {
        self.arguments
            .iter()
            .zip(held)
            .map(|(argument, held)| {
                let held = PassedArgument::new(argument.passed, held, self.rules);
                let passed = argument.passing.pass(held, lender);
                lender.receive(&passed, argument.passed.value.span);
                passed
            })
            .collect()
    }
}
