use super::argument_passing::Passing;
use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::lender::Lender;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::passing::{PassedArgument, WrittenBorrow};
use super::place_holdings::PlaceHoldings;
use super::place_walk::{PlaceWalk, WalkedPlace};
use super::point_id::PointId;
use super::taken_parameter::TakenParameter;
use super::waiting::{ArgumentValue, EvaluatedArgument};
use crate::ownership::loan_slots::SlotLinks;
use crate::source::Span;
use crate::types::TypedArgument;

pub struct FittedPassing<'w> {
    argument: &'w TypedArgument,
    passing: &'static dyn Passing,
    lent_at_the_call: Option<WrittenBorrow<'w>>,
    layers_taken_off: usize,
    onto_the_parameter: SlotLinks,
}

impl<'w> FittedPassing<'w> {
    pub fn new(
        argument: &'w TypedArgument,
        parameter: &TakenParameter<'_>,
        rules: &LoanRules<'_>,
    ) -> Self {
        let passing = <dyn Passing>::of(argument, parameter.ty(), rules);
        let layers_taken_off = rules.values().layers_taken_off(argument, parameter.ty());
        let references = argument.value.ty.depth_of_references_and_muts();
        let hidden = parameter.references_hidden(references.saturating_sub(layers_taken_off));
        Self {
            argument,
            passing,
            lent_at_the_call: WrittenBorrow::as_mut(&argument.value)
                .filter(|_| parameter.lends_a_written_mut_at_the_call()),
            layers_taken_off,
            onto_the_parameter: rules.values().onto_the_shown_type(hidden),
        }
    }

    pub fn is_lent_at_the_call(&self) -> bool {
        self.lent_at_the_call.is_some()
    }

    pub fn claimed(&self, builder: &mut BodyBuilder<'_>, at: PointId) -> PointId {
        let lending = (self.lent_at_the_call.as_ref()).and_then(WrittenBorrow::lending);
        let Some(lending) = lending else {
            return at;
        };
        let claimed = builder.join(&[at]);
        builder.lender(claimed).access(lending.access());
        claimed
    }

    pub fn evaluated(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> EvaluatedArgument {
        let walked = self.walked(walk, at);
        let value = if self.is_lent_at_the_call() || self.passing.waits_for_the_call() {
            ArgumentValue::Waiting(walked.held)
        } else {
            let mut lender = walk.builder().lender(walked.end);
            ArgumentValue::Passed(self.pass(walked.held, &mut lender))
        };
        EvaluatedArgument {
            evaluated_at: walked.end,
            value,
        }
    }

    fn walked(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> WalkedPlace {
        let value =
            (self.lent_at_the_call.as_ref()).map_or(&self.argument.value, WrittenBorrow::place);
        if self.lends_its_results_as_mut() {
            walk.lend_results_of(value);
        }
        if self.takes_the_place() {
            return PlaceWalk::new(walk).walk(value, at);
        }
        let read = walk.expr(value, at);
        WalkedPlace {
            end: read.end,
            held: PlaceHoldings::from(read.held),
        }
    }

    fn lends_its_results_as_mut(&self) -> bool {
        !self.is_lent_at_the_call() && self.passing.lends_its_results_as_mut()
    }

    fn takes_the_place(&self) -> bool {
        self.is_lent_at_the_call() || self.passing.takes_the_place()
    }

    pub fn span(&self) -> Span {
        self.argument.value.span
    }

    pub fn pass(&self, held: PlaceHoldings, lender: &mut Lender<'_>) -> PassedHoldings {
        let held = match &self.lent_at_the_call {
            Some(written) => written.lent(held, lender).into(),
            None => held,
        };
        let argument = PassedArgument::new(self.argument, self.layers_taken_off, held);
        (self.passing.pass(argument, lender)).moved(&self.onto_the_parameter)
    }
}

#[cfg(test)]
mod tests {
    use super::FittedPassing;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::call_site::CallSite;
    use crate::ownership::loans::loan_source::LoanSource;
    use crate::ownership::loans::taken_parameter::TakenParameter;
    use crate::types::PassedCall;

    struct FirstArgument;

    impl FirstArgument {
        const PROGRAM: &str = r#"
(defn keep! (numbers added) (push! numbers added) added)
(defn main ()
  (local v (vec 1))
  (local called (keep! (mut v) 1))
  (local paired (pair (mut v) 1))
  (println called (second paired)))
"#;

        fn takes_the_place(call: &str) -> bool {
            let source = LambdaSource::new(Self::PROGRAM);
            let rules = LoanSource::rules(source.program());
            let site = PassedCall::of(source.bound(call)).map(CallSite::new);
            let site = site.expect("the value is a call");
            let parameter = TakenParameter::of_call(&site, 0, &rules);
            FittedPassing::new(&site.arguments()[0], &parameter, &rules).takes_the_place()
        }
    }

    #[test]
    fn a_written_mut_takes_its_place_only_where_the_call_lends_it() {
        assert!(FirstArgument::takes_the_place("called"));
        assert!(!FirstArgument::takes_the_place("paired"));
    }
}
