use rustc_hash::{FxHashMap, FxHashSet};

use super::lambda_address::LambdaAddress;
use super::returning::Returning;
use crate::ownership::subtree::ChildVisit;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub struct LambdaNesting<'p> {
    lambdas: Vec<Returning<'p>>,
    parents: FxHashMap<LambdaAddress, LambdaAddress>,
}

impl<'p> LambdaNesting<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        let mut nesting = Self {
            lambdas: Vec::new(),
            parents: FxHashMap::default(),
        };
        for definition in program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
        {
            nesting.collect_definition(&definition.value);
        }
        nesting
    }

    pub fn lambdas(&self) -> impl Iterator<Item = Returning<'p>> + '_ {
        self.lambdas.iter().copied()
    }

    pub fn outermost_around(&self, lambda: &'p TypedLambda) -> &'p TypedLambda {
        let mut outermost = LambdaAddress::of(lambda);
        while let Some(parent) = self.parents.get(&outermost) {
            outermost = *parent;
        }
        self.lambdas()
            .map(|returning| returning.lambda())
            .find(|candidate| LambdaAddress::of(candidate) == outermost)
            .unwrap_or(lambda)
    }

    pub fn ancestors_of(&self, marked: &FxHashSet<LambdaAddress>) -> FxHashSet<LambdaAddress> {
        let mut ancestors = FxHashSet::default();
        for lambda in marked {
            let mut next = self.parents.get(lambda);
            while let Some(&parent) = next
                && ancestors.insert(parent)
            {
                next = self.parents.get(&parent);
            }
        }
        ancestors
    }

    fn collect_definition(&mut self, value: &'p TypedExpr) {
        let function = match &value.kind {
            TypedExprKind::Fn(function) => {
                self.lambdas.push(Returning::Function(function));
                Some(LambdaAddress::of(function))
            }
            _ => None,
        };
        for child in value.children() {
            self.collect_closures(child, function);
        }
    }

    fn collect_closures(&mut self, expr: &'p TypedExpr, enclosing: Option<LambdaAddress>) {
        let mut innermost = enclosing;
        if let TypedExprKind::Fn(closure) = &expr.kind {
            let address = LambdaAddress::of(closure);
            self.lambdas.push(Returning::Closure(closure));
            if let Some(parent) = enclosing {
                self.parents.insert(address, parent);
            }
            innermost = Some(address);
        }
        ChildVisit::of(expr).each(&mut |child| self.collect_closures(child, innermost));
    }
}
