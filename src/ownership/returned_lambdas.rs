use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::definitions::LocalDefinitions;
use super::lambda_address::LambdaAddress;
use super::outer_captures::OuterCaptures;
use crate::types::{
    CopyRules, ReturnedValues, TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};

pub struct ReturnedLambdas {
    lambdas: FxHashSet<LambdaAddress>,
}

impl ReturnedLambdas {
    pub fn mark(program: &mut TypedProgram) {
        let returned = Self::of(program);
        if returned.lambdas.is_empty() {
            return;
        }
        for definition in program
            .modules
            .iter_mut()
            .flat_map(|module| &mut module.definitions)
        {
            returned.mark_expr(&mut definition.value);
        }
    }

    fn of(program: &TypedProgram) -> Self {
        let values = ReturnedValues::new(program);
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let mut definitions = LocalDefinitions::default();
        let mut lambdas = FxHashSet::default();
        for returning in Self::lambdas_in(program) {
            let owned = definitions.of(returning);
            let outer = OuterCaptures::new(&owned, &copy);
            lambdas.extend(
                values
                    .closures(returning)
                    .into_iter()
                    .filter_map(TypedExpr::lambda_value)
                    .filter(|closure| outer.may_be_copied_by(closure))
                    .map(LambdaAddress::of),
            );
        }
        Self { lambdas }
    }

    fn lambdas_in(program: &TypedProgram) -> Vec<&TypedLambda> {
        let mut lambdas = Vec::new();
        for definition in program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
        {
            Self::collect_lambdas(&definition.value, &mut lambdas);
        }
        lambdas
    }

    fn collect_lambdas<'p>(expr: &'p TypedExpr, lambdas: &mut Vec<&'p TypedLambda>) {
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            lambdas.push(lambda);
        }
        for child in expr.children() {
            Self::collect_lambdas(child, lambdas);
        }
    }

    fn mark_expr(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &mut expr.kind
            && self.lambdas.contains(&LambdaAddress::of(lambda))
        {
            Rc::make_mut(lambda).facts.returned = true;
        }
        for child in expr.children_mut() {
            self.mark_expr(child);
        }
    }
}
