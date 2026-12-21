use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::definitions::LocalDefinitions;
use super::lambda_address::LambdaAddress;
use super::later_change_reads::LaterChangeReads;
use super::outer_captures::OuterCaptures;
use crate::core::BindingId;
use crate::types::{
    CopyRules, ReturnedValues, TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};

pub struct ReturnedLambdas {
    lambdas: FxHashMap<LambdaAddress, Vec<BindingId>>,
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
        let mut lambdas = FxHashMap::default();
        for returning in Self::lambdas_in(program) {
            let owned = definitions.of(returning.lambda());
            let outer = OuterCaptures::new(&owned, &copy);
            lambdas.extend(
                values
                    .closures(returning.lambda())
                    .into_iter()
                    .filter(|value| !returning.reads_a_change_of(value))
                    .filter_map(TypedExpr::lambda_value)
                    .filter(|closure| outer.may_be_copied_by(closure))
                    .map(|closure| (LambdaAddress::of(closure), outer.copied_by(closure))),
            );
        }
        Self { lambdas }
    }

    fn lambdas_in(program: &TypedProgram) -> Vec<Returning<'_>> {
        let mut lambdas = Vec::new();
        for definition in program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
        {
            if let TypedExprKind::Fn(function) = &definition.value.kind {
                lambdas.push(Returning::Function(function));
            }
            for child in definition.value.children() {
                Self::collect_closures(child, &mut lambdas);
            }
        }
        lambdas
    }

    fn collect_closures<'p>(expr: &'p TypedExpr, lambdas: &mut Vec<Returning<'p>>) {
        if let TypedExprKind::Fn(closure) = &expr.kind {
            lambdas.push(Returning::Closure(closure));
        }
        for child in expr.children() {
            Self::collect_closures(child, lambdas);
        }
    }

    fn mark_expr(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &mut expr.kind
            && let Some(copied) = self.lambdas.get(&LambdaAddress::of(lambda))
        {
            let facts = &mut Rc::make_mut(lambda).facts;
            facts.returned = true;
            facts.copied_captures.clone_from(copied);
        }
        for child in expr.children_mut() {
            self.mark_expr(child);
        }
    }
}

enum Returning<'p> {
    Function(&'p TypedLambda),
    Closure(&'p TypedLambda),
}

impl Returning<'_> {
    fn lambda(&self) -> &TypedLambda {
        match self {
            Self::Function(lambda) | Self::Closure(lambda) => lambda,
        }
    }

    fn reads_a_change_of(&self, closure: &TypedExpr) -> bool {
        match self {
            // TODO rm-081d: report a function's read of a local that its returned closure changes.
            Self::Function(_) => false,
            Self::Closure(lambda) => LaterChangeReads::of(lambda).reads_a_change_of(closure),
        }
    }
}
