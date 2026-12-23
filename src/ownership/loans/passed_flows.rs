use super::closure_flow::ClosureFlow;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::lender::Lender;
use super::loan_rules::LoanRules;
use crate::ownership::loan_slots::{FlowSource, FunctionLinks, PassedFunctions, SlotLinks};
use crate::types::{PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub struct PassedFlows<'c> {
    callee: &'c TypedExpr,
    rules: &'c LoanRules<'c>,
    closures: Vec<(usize, ClosureFlow<'c>)>,
    functions: PassedFunctions,
}

impl<'c> PassedFlows<'c> {
    pub fn of(call: PassedCall<'c>, bodies: &dyn LambdaBodies<'c>) -> Option<Self> {
        let Type::Function(_, parameters, result) = &call.callee.ty else {
            return None;
        };
        let rules = bodies.rules();
        let holding = rules.borrow_holding_types();
        let gives_a_borrow = |ty: &Type| match ty {
            Type::Function(_, _, given) => holding.include(given),
            _ => false,
        };
        if !parameters.iter().any(gives_a_borrow) || !holding.include(result) {
            return None;
        }
        let passed = || (call.arguments.iter().zip(parameters)).enumerate();
        let closures: Vec<_> = passed()
            .filter(|(_, (_, parameter))| gives_a_borrow(parameter))
            .filter_map(|(position, (argument, _))| {
                Some((position, Self::closure_flow(argument, bodies)?))
            })
            .collect();
        let functions: Vec<_> = passed()
            .map(|(position, (argument, parameter))| {
                let closure = closures.iter().find(|(known, _)| *known == position);
                match closure {
                    Some((_, flow)) => Some(flow.links()),
                    None if gives_a_borrow(parameter) => Self::named_links(&argument.value, rules),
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
        let (TypedExprKind::Leaf(TypedLeaf::Global(_)), Type::Function(_, parameters, _)) =
            (&function.kind, &function.ty)
        else {
            return None;
        };
        let links = (0..parameters.len()).map(|position| rules.ties().links(function, position));
        Some(FunctionLinks::new(links.collect()))
    }

    pub fn links(&self, position: usize) -> SlotLinks {
        self.links_from(FlowSource::Argument(position))
    }

    fn links_from(&self, source: FlowSource) -> SlotLinks {
        (self.rules.ties()).links_through(self.callee, source, &self.functions)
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
