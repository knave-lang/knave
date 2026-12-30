use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

#[derive(Default)]
pub struct WrittenBody {
    parameters: FxHashSet<BindingId>,
    binding_bodies: FxHashMap<BindingId, LambdaAddress>,
    making_bodies: FxHashMap<LambdaAddress, LambdaAddress>,
    mentions: FxHashMap<BindingId, usize>,
}

impl WrittenBody {
    pub fn of(function: &TypedLambda) -> Self {
        let mut body = Self {
            parameters: (function.params.iter())
                .map(|parameter| parameter.binding)
                .collect(),
            ..Self::default()
        };
        body.collect_lambda(function);
        body
    }

    pub fn has_parameter(&self, local: BindingId) -> bool {
        self.parameters.contains(&local)
    }

    pub fn binds_beside(&self, local: BindingId, closure: &TypedLambda) -> bool {
        let making = self.making_bodies.get(&LambdaAddress::of(closure));
        making.is_some() && making == self.binding_bodies.get(&local)
    }

    pub fn mentions(&self, local: BindingId) -> usize {
        self.mentions.get(&local).copied().unwrap_or_default()
    }

    fn collect_lambda(&mut self, lambda: &TypedLambda) {
        let body = LambdaAddress::of(lambda);
        let bound = lambda.binders().map(|binder| (binder.binding, body));
        self.binding_bodies.extend(bound);
        for expr in lambda.body.expressions() {
            self.collect(expr, body);
        }
    }

    fn collect(&mut self, expr: &TypedExpr, body: LambdaAddress) {
        match &expr.kind {
            TypedExprKind::Fn(closure) => {
                self.making_bodies.insert(LambdaAddress::of(closure), body);
                self.collect_lambda(closure);
            }
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                *self.mentions.entry(*local).or_default() += 1;
            }
            _ => self.collect_parts(expr, body),
        }
    }

    fn collect_parts(&mut self, expr: &TypedExpr, body: LambdaAddress) {
        let bound = (expr.binders().into_iter()).map(|binder| (binder.binding, body));
        self.binding_bodies.extend(bound);
        for child in expr.children() {
            self.collect(child, body);
        }
    }
}
