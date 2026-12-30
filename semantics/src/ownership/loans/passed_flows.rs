use super::closure_flow::ClosureFlow;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::lender::Lender;
use super::loan_rules::LoanRules;
use super::outlived_borrows::OutlivedBorrows;
use crate::ownership::loan_slots::{
    FlowSource, FunctionLinks, PassedFunctions, SlotLinks, SlotMove, WantedSlots,
};
use crate::types::{PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub struct PassedFlows<'c> {
    callee: &'c TypedExpr,
    rules: &'c LoanRules<'c>,
    closures: Vec<(usize, ClosureFlow<'c>)>,
    functions: PassedFunctions,
}

impl<'c> PassedFlows<'c> {
    pub fn of(call: PassedCall<'c>, bodies: &dyn LambdaBodies<'c>) -> Option<Self> {
        let rules = bodies.rules();
        let parameters = Self::parameters_that_may_lend(call.callee, rules)?;
        let passed = || (call.arguments.iter().zip(parameters)).enumerate();
        let closures: Vec<_> = passed()
            .filter(|(_, (_, parameter))| Self::gives_a_borrow(parameter, rules))
            .filter_map(|(position, (argument, _))| {
                Some((position, Self::closure_flow(argument, bodies)?))
            })
            .collect();
        let functions: Vec<_> = passed()
            .map(|(position, (argument, parameter))| {
                let closure = closures.iter().find(|(known, _)| *known == position);
                match closure {
                    Some((_, flow)) => Some(flow.links()),
                    None if Self::gives_a_borrow(parameter, rules) => {
                        Self::named_links(&argument.value, rules)
                    }
                    None => None,
                }
            })
            .collect();
        functions.iter().any(Option::is_some).then(|| Self {
            callee: call.callee,
            rules,
            closures,
            functions: PassedFunctions::new(functions),
        })
    }

    fn parameters_that_may_lend<'t>(
        callee: &'t TypedExpr,
        rules: &LoanRules<'_>,
    ) -> Option<&'t [Type]> {
        let (parameters, result) = (callee.ty.parameters()?, callee.ty.function_result()?);
        let takes_a_lender = (parameters.iter()).any(|taken| Self::gives_a_borrow(taken, rules));
        (takes_a_lender && rules.borrow_holding_types().include(result)).then_some(parameters)
    }

    pub fn gives_a_borrow(parameter: &Type, rules: &LoanRules<'_>) -> bool {
        (parameter.function_result())
            .is_some_and(|given| rules.borrow_holding_types().include(given))
    }

    fn closure_flow(
        argument: &'c TypedArgument,
        bodies: &dyn LambdaBodies<'c>,
    ) -> Option<ClosureFlow<'c>> {
        match &argument.value.kind {
            TypedExprKind::Fn(lambda) => ClosureFlow::of(lambda, bodies),
            _ => None,
        }
    }

    fn named_links(function: &TypedExpr, rules: &LoanRules<'_>) -> Option<FunctionLinks> {
        let (TypedExprKind::Leaf(TypedLeaf::Global(..)), Type::Function(_, parameters, _)) =
            (&function.kind, &function.ty)
        else {
            return None;
        };
        let links =
            (0..parameters.len()).map(|position| rules.values().call_links(function, position));
        Some(FunctionLinks::new(links.collect()))
    }

    pub fn show(&self, position: usize) -> bool {
        self.functions.at(position).is_some()
    }

    pub fn links(&self, position: usize) -> SlotLinks {
        let parameters = self.callee.ty.parameters().unwrap_or_default();
        let outlived = OutlivedBorrows::new(self.rules);
        let held = (parameters.get(position)).map_or(SlotMove::STAY.into(), |parameter| {
            outlived.links_in(parameter)
        });
        held.then(&self.links_from(FlowSource::Argument(position)))
    }

    pub fn wanted_of_closures(&self, wanted: &WantedSlots) -> Vec<(usize, WantedSlots)> {
        (self.closures.iter())
            .map(|(position, _)| (*position, FlowSource::ResultOfFunction(*position)))
            .map(|(position, result)| (position, wanted.reaching(&self.links_from(result))))
            .collect()
    }

    fn links_from(&self, source: FlowSource) -> SlotLinks {
        match self.rules.values().ties_through_functions() {
            Some(ties) => ties.links_through(self.callee, source, &self.functions),
            None => SlotMove::STAY.into(),
        }
    }

    pub fn captured(&self, lender: &mut Lender<'_>) -> Holdings {
        (self.closures.iter())
            .map(|(position, flow)| (*position, flow.captured(lender)))
            .filter(|(_, captured)| !captured.is_empty())
            .map(|(position, captured)| {
                captured.moved(&self.links_from(FlowSource::ResultOfFunction(position)))
            })
            .fold(Holdings::default(), Holdings::merged)
    }
}

#[cfg(test)]
mod tests {
    use super::PassedFlows;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::{Slot, SlotStep};
    use crate::ownership::loans::body_walk::BodyWalk;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::loan_source::LoanSource;
    use crate::types::PassedCall;

    struct NamedFunctionFixture {
        source: LambdaSource,
    }

    impl NamedFunctionFixture {
        const PROGRAM: &str = r#"
(type second-of (where ('a 'b) (fn ((pair (ref 'a str) (ref 'b str))) (ref 'b str))))
(defn second-of (p) (second p))
(type beside
  (where ('a 'b c)
    (fn ((pair (ref 'a str) (ref 'b str)) (fn ((pair (ref 'a str) (ref 'b str))) c))
      (pair (ref 'a str) c))))
(defn beside (item read) (pair (first item) (read item)))
(defn main ()
  (local both (beside (pair "a" "b") second-of))
  (println (first both)))
"#;

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::PROGRAM),
            }
        }

        fn half(index: usize) -> Slot {
            Slot::TOP.step(SlotStep::Argument(index))
        }

        fn slots_given(&self, half: usize, rules: &LoanRules<'_>) -> Vec<Slot> {
            let call = PassedCall::of(self.source.bound("both")).expect("the value is a call");
            let flows = PassedFlows::of(call, &BodyWalk::new(rules))
                .expect("the call passes a named function");
            flows.links(0).carry(Self::half(half)).collect()
        }
    }

    #[test]
    fn a_named_function_gives_only_the_half_that_its_type_ties() {
        let call = NamedFunctionFixture::new();
        let rules = LoanSource::rules(call.source.program());
        let [first, second] = [0, 1].map(NamedFunctionFixture::half);
        assert_eq!(call.slots_given(0, &rules), [first]);
        assert_eq!(call.slots_given(1, &rules), [second]);
    }

    #[test]
    fn a_named_function_keeps_a_whole_value_in_place() {
        let call = NamedFunctionFixture::new();
        let rules = LoanSource::whole_rules(call.source.program());
        assert_eq!(call.slots_given(0, &rules), [NamedFunctionFixture::half(0)]);
        assert_eq!(call.slots_given(1, &rules), [NamedFunctionFixture::half(1)]);
    }
}
