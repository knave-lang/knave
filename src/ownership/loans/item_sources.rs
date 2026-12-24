use super::expression_walk::ExpressionWalk;
use super::item_roots::ItemRoots;
use crate::types::{Type, TypedArgument, TypedExpr, TypedLambda};

pub struct ItemSources<'c, 'w> {
    walk: &'c dyn ExpressionWalk<'w>,
    item: &'w Type,
}

impl<'c, 'w> ItemSources<'c, 'w> {
    pub fn of_an_iterator_from(
        callee: &'w TypedExpr,
        walk: &'c dyn ExpressionWalk<'w>,
    ) -> Option<Self> {
        let Type::Named(_, items) = Self::result_of(callee)
            .filter(|result| walk.rules().borrow_holding_types().is_iterator(result))?
        else {
            return None;
        };
        let item = items.first()?;
        Some(Self { walk, item })
    }

    pub fn of_arguments(&self, arguments: &'w [TypedArgument]) -> Vec<Option<ItemRoots>> {
        let closures: Vec<Option<ItemRoots>> = (arguments.iter())
            .map(|argument| self.of_closure(&argument.value))
            .collect();
        let made_by_a_closure = (arguments.iter().zip(&closures))
            .any(|(argument, roots)| self.makes_every_item(&argument.value, roots.as_ref()));
        (closures.into_iter())
            .map(|roots| roots.or_else(|| made_by_a_closure.then(ItemRoots::default)))
            .collect()
    }

    fn of_closure(&self, closure: &'w TypedExpr) -> Option<ItemRoots> {
        let result = Self::result_of(closure)?;
        if !(self.walk.rules().borrow_holding_types()).include(result) {
            return Some(ItemRoots::default());
        }
        let facts = self.walk.facts_apart(Self::lambda_of(closure, self.walk)?);
        Some(facts.origins().item_roots())
    }

    fn makes_every_item(&self, closure: &'w TypedExpr, roots: Option<&ItemRoots>) -> bool {
        let (Some(roots), Some(lambda)) = (roots, Self::lambda_of(closure, self.walk)) else {
            return false;
        };
        Self::result_of(closure) == Some(self.item)
            && (lambda.params.iter()).all(|parameter| !roots.are_held_from(parameter.binding))
    }

    pub fn lambda_of(
        closure: &'w TypedExpr,
        walk: &dyn ExpressionWalk<'w>,
    ) -> Option<&'w TypedLambda> {
        (closure.lambda_value()).or_else(|| Some(walk.named_closure(closure)?.lambda))
    }

    fn result_of(function: &TypedExpr) -> Option<&Type> {
        match function.ty.referent() {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }
}
