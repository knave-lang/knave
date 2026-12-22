use super::iterated_items::IteratedItems;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TemplateTies, Type, TypedExpr};

pub struct CertainTies<'p> {
    ties: ResultTies<'p>,
    items: IteratedItems<'p>,
}

impl<'p> CertainTies<'p> {
    pub fn new(ties: ResultTies<'p>, items: IteratedItems<'p>) -> Self {
        Self { ties, items }
    }

    fn result_surely_holds_its_ties(&self, callee: &TypedExpr) -> bool {
        let Type::Function(_, parameters, result) = &callee.ty else {
            return false;
        };
        let takes_a_function = parameters
            .iter()
            .any(|parameter| matches!(parameter, Type::Function(..)));
        let keeps_what_it_takes = self.items.exist_in(result)
            || parameters
                .iter()
                .all(|parameter| self.items.borrow_from_the_source(parameter));
        !takes_a_function && keeps_what_it_takes
    }
}

impl CallTies for CertainTies<'_> {
    fn of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        self.result_surely_holds_its_ties(callee)
            .then(|| self.ties.of(callee))
            .flatten()
    }

    fn opaque_result_captures(
        &self,
        _callee: &TypedExpr,
        _can_keep_a_closure: &dyn Fn(&Type) -> bool,
    ) -> Vec<usize> {
        Vec::new()
    }
}
