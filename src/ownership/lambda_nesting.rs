use rustc_hash::{FxHashMap, FxHashSet};

use super::lambda_address::LambdaAddress;
use super::returning::Returning;
use crate::core::BindingId;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub struct LambdaNesting<'p> {
    lambdas: Vec<NestedLambda<'p>>,
    parents: FxHashMap<LambdaAddress, LambdaAddress>,
}

#[derive(Clone, Copy)]
pub struct NestedLambda<'p> {
    pub definition: BindingId,
    pub returning: Returning<'p>,
}

impl<'p> LambdaNesting<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self::of_each(Self::definitions_of(program))
    }

    pub fn of_definitions(program: &'p TypedProgram, definitions: &FxHashSet<BindingId>) -> Self {
        Self::of_each(
            Self::definitions_of(program)
                .filter(|definition| definitions.contains(&definition.binding)),
        )
    }

    fn definitions_of(program: &'p TypedProgram) -> impl Iterator<Item = &'p TypedDefinition> {
        (program.modules.iter()).flat_map(|module| &module.definitions)
    }

    fn of_each(definitions: impl Iterator<Item = &'p TypedDefinition>) -> Self {
        let mut nesting = Self {
            lambdas: Vec::new(),
            parents: FxHashMap::default(),
        };
        definitions.for_each(|definition| nesting.collect_definition(definition));
        nesting
    }

    pub fn lambdas(&self) -> impl Iterator<Item = NestedLambda<'p>> + '_ {
        self.lambdas.iter().copied()
    }

    pub fn outermost_around(&self, lambda: &'p TypedLambda) -> &'p TypedLambda {
        let mut outermost = LambdaAddress::of(lambda);
        while let Some(parent) = self.parents.get(&outermost) {
            outermost = *parent;
        }
        self.lambdas()
            .map(|nested| nested.returning.lambda())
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

    fn collect_definition(&mut self, definition: &'p TypedDefinition) {
        let function = match &definition.value.kind {
            TypedExprKind::Fn(function) => {
                self.add(definition, Returning::Function(function));
                Some(LambdaAddress::of(function))
            }
            _ => None,
        };
        for child in definition.value.children() {
            self.collect_closures(definition, child, function);
        }
    }

    fn add(&mut self, definition: &TypedDefinition, returning: Returning<'p>) {
        self.lambdas.push(NestedLambda {
            definition: definition.binding,
            returning,
        });
    }

    fn collect_closures(
        &mut self,
        definition: &TypedDefinition,
        expr: &'p TypedExpr,
        enclosing: Option<LambdaAddress>,
    ) {
        let mut innermost = enclosing;
        if let TypedExprKind::Fn(closure) = &expr.kind {
            let address = LambdaAddress::of(closure);
            self.add(definition, Returning::Closure(closure));
            if let Some(parent) = enclosing {
                self.parents.insert(address, parent);
            }
            innermost = Some(address);
        }
        for child in expr.children() {
            self.collect_closures(definition, child, innermost);
        }
    }
}
