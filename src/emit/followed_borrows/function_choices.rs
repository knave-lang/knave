use std::rc::Rc;

use crate::emit::callee_signatures::CalleeSignatures;
use crate::ownership::CalledSignature;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda};

pub enum KnownFunction<'e, 'p> {
    Signature(Rc<CalledSignature<'p>>),
    Closure(&'e TypedLambda),
    Unseen(&'e TypedExpr),
}

impl<'e> KnownFunction<'e, '_> {
    fn given_out_by(&self, call: PassedCall<'e>) -> Option<Vec<&'e TypedExpr>> {
        match self {
            Self::Closure(lambda) if lambda.params.is_empty() => Some(vec![lambda.body.tail()?]),
            Self::Signature(signature) => (signature.shape().returned_parameters()?.into_iter())
                .map(|position| Some(&call.arguments.get(position)?.value))
                .collect(),
            _ => None,
        }
    }
}

pub struct FunctionChoices<'c, 'p> {
    signatures: &'c CalleeSignatures<'p>,
}

impl<'c, 'p> FunctionChoices<'c, 'p> {
    pub fn new(signatures: &'c CalleeSignatures<'p>) -> Self {
        Self { signatures }
    }

    pub fn of<'e>(&self, function: &'e TypedExpr) -> Vec<KnownFunction<'e, 'p>> {
        match &function.kind {
            TypedExprKind::Fn(lambda) => vec![KnownFunction::Closure(lambda)],
            TypedExprKind::Borrow(_, function) => self.of(function),
            TypedExprKind::Control(control) => self.of_each(control.results()),
            TypedExprKind::Recur(_) => Vec::new(),
            _ => (self.returned_by_a_call(function)).unwrap_or_else(|| vec![self.named(function)]),
        }
    }

    fn returned_by_a_call<'e>(
        &self,
        function: &'e TypedExpr,
    ) -> Option<Vec<KnownFunction<'e, 'p>>> {
        let call = PassedCall::of(function)?;
        if let Some(lambda) = TypedLambda::inlinable_literal(call.callee) {
            return Some(self.of(lambda.body.tail()?));
        }
        let returned = (self.of(call.callee).iter())
            .map(|callee| callee.given_out_by(call))
            .collect::<Option<Vec<_>>>()?;
        Some(self.of_each(returned.into_iter().flatten().collect()))
    }

    fn named<'e>(&self, function: &'e TypedExpr) -> KnownFunction<'e, 'p> {
        (self.signatures.of(function))
            .map_or(KnownFunction::Unseen(function), KnownFunction::Signature)
    }

    fn of_each<'e>(&self, results: Vec<&'e TypedExpr>) -> Vec<KnownFunction<'e, 'p>> {
        (results.into_iter())
            .flat_map(|result| self.of(result))
            .collect()
    }
}
