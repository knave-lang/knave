use std::ops::Range;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

type DefinitionOrder = FxHashMap<BindingId, usize>;

#[derive(Default)]
pub(in crate::ownership) struct DefinitionRanges {
    collected: FxHashMap<LambdaAddress, DefinitionRange>,
}

#[derive(Clone)]
pub(in crate::ownership) struct DefinitionRange {
    order: Rc<DefinitionOrder>,
    range: Range<usize>,
}

#[derive(Default)]
struct DefinitionNumbering {
    order: DefinitionOrder,
    next: usize,
    ranges: Vec<(LambdaAddress, Range<usize>)>,
}

impl DefinitionRanges {
    pub(in crate::ownership) fn of(&mut self, lambda: &TypedLambda) -> DefinitionRange {
        let address = LambdaAddress::of(lambda);
        if !self.collected.contains_key(&address) {
            self.collect(lambda);
        }
        self.collected[&address].clone()
    }

    fn collect(&mut self, lambda: &TypedLambda) {
        let mut numbering = DefinitionNumbering::default();
        numbering.number_lambda(lambda);
        let order = Rc::new(numbering.order);
        for (address, range) in numbering.ranges {
            let order = Rc::clone(&order);
            self.collected
                .insert(address, DefinitionRange { order, range });
        }
    }
}

impl DefinitionRange {
    pub(in crate::ownership) fn contains(&self, binding: BindingId) -> bool {
        self.order
            .get(&binding)
            .is_some_and(|position| self.range.contains(position))
    }
}

impl DefinitionNumbering {
    fn number_lambda(&mut self, lambda: &TypedLambda) {
        let start = self.next;
        for binder in lambda.binders() {
            self.number(binder.binding);
        }
        for expr in lambda.body.expressions() {
            self.number_in(expr);
        }
        self.ranges
            .push((LambdaAddress::of(lambda), start..self.next));
    }

    fn number_in(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            return self.number_lambda(lambda);
        }
        for binder in expr.binders() {
            self.number(binder.binding);
        }
        for child in expr.children() {
            self.number_in(child);
        }
    }

    fn number(&mut self, binding: BindingId) {
        self.order.insert(binding, self.next);
        self.next += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::DefinitionRanges;
    use crate::ownership::lambda_source::LambdaSource;

    struct RangeFixture {
        source: LambdaSource,
        ranges: DefinitionRanges,
    }

    impl RangeFixture {
        const NESTED_LAMBDAS: &str = "
            (defn main ()
              (local model \"Leaf\")
              (local describe (fn (make)
                (local label (fn (year) (local doubled (* year 2)) doubled))
                (local shown (label 2024))
                shown))
              (describe \"Nissan\"))";
        const NAMES: [&str; 4] = ["model", "label", "doubled", "shown"];

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::NESTED_LAMBDAS),
                ranges: DefinitionRanges::default(),
            }
        }

        fn names_defined_in(&mut self, lambda: &str) -> Vec<&str> {
            let range = self.ranges.of(self.source.lambda(lambda));
            Self::NAMES
                .into_iter()
                .filter(|name| range.contains(self.source.binder(name).binding))
                .collect()
        }
    }

    #[test]
    fn a_lambda_defines_its_own_locals_and_those_of_each_lambda_inside_it() {
        assert_eq!(
            RangeFixture::new().names_defined_in("describe"),
            ["label", "doubled", "shown"]
        );
    }

    #[test]
    fn a_nested_lambda_collected_with_its_enclosing_lambda_defines_only_its_own_locals() {
        let mut fixture = RangeFixture::new();
        fixture.names_defined_in("describe");
        assert_eq!(fixture.ranges.collected.len(), 2);
        assert_eq!(fixture.names_defined_in("label"), ["doubled"]);
    }
}
