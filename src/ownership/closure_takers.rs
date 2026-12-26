use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedModule};

pub(super) struct ClosureTakers {
    definitions: FxHashSet<BindingId>,
}

impl ClosureTakers {
    pub(super) fn of(modules: &[TypedModule]) -> Self {
        let definitions = (modules.iter().flat_map(|module| &module.definitions))
            .filter(|definition| !Self::lambdas_of(definition).is_empty())
            .map(|definition| definition.binding)
            .collect();
        Self { definitions }
    }

    pub(super) fn lambdas_in<'e>(&self, modules: &'e [TypedModule]) -> Vec<&'e TypedLambda> {
        (modules.iter().flat_map(|module| &module.definitions))
            .filter(|definition| self.definitions.contains(&definition.binding))
            .flat_map(Self::lambdas_of)
            .collect()
    }

    pub(super) fn closures_taken_by(lambda: &TypedLambda) -> impl Iterator<Item = BindingId> {
        (lambda.params.iter())
            .filter(|param| param.ty.holds_function())
            .map(|param| param.binding)
    }

    fn lambdas_of(definition: &TypedDefinition) -> Vec<&TypedLambda> {
        let mut takers = Vec::new();
        Self::collect(&definition.value, &mut takers);
        takers
    }

    fn collect<'e>(expr: &'e TypedExpr, takers: &mut Vec<&'e TypedLambda>) {
        let TypedExprKind::Fn(lambda) = &expr.kind else {
            for child in expr.children() {
                Self::collect(child, takers);
            }
            return;
        };
        if Self::closures_taken_by(lambda).next().is_some() {
            takers.push(lambda);
        }
        for child in lambda.body.expressions() {
            Self::collect(child, takers);
        }
    }
}
