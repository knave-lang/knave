use super::coerced_reads::CoercedReads;
use super::held_borrows::HeldBorrows;
use super::iterated_items::IteratedItems;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{PositionTie, TemplateTies, Type, TypedExpr, TypedProgram};

pub struct CertainTies<'p> {
    ties: ResultTies<'p>,
    items: IteratedItems<'p>,
    borrows: HeldBorrows<'p>,
    coerced: CoercedReads<'p>,
}

impl<'p> CertainTies<'p> {
    pub fn new(program: &'p TypedProgram, items: IteratedItems<'p>) -> Self {
        Self {
            ties: ResultTies::new(program),
            items,
            borrows: HeldBorrows::new(program),
            coerced: CoercedReads::new(program),
        }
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

    fn whole_ties(&self, callee: &TypedExpr, ties: TemplateTies) -> TemplateTies {
        if let Some(named) = self.ties.named_in_the_signature(callee) {
            return ties.keeping(|position, _| named.include(position));
        }
        match &callee.ty {
            Type::Function(_, parameters, result) => ties.keeping(|position, tie| {
                self.borrows
                    .all_fit_in(result, Self::tied_type(&parameters[position], tie))
            }),
            _ => ties,
        }
    }

    fn tied_type(parameter: &Type, tie: PositionTie) -> &Type {
        match (parameter, tie) {
            (Type::Ref(_, inner) | Type::Mut(_, inner), PositionTie::HeldBeneath) => inner,
            _ => parameter,
        }
    }
}

impl CallTies for CertainTies<'_> {
    fn of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        self.result_surely_holds_its_ties(callee)
            .then(|| self.ties.of(callee))
            .flatten()
            .map(|ties| self.whole_ties(callee, ties))
    }

    fn opaque_result_captures(
        &self,
        _callee: &TypedExpr,
        _can_keep_a_closure: &dyn Fn(&Type) -> bool,
    ) -> Vec<usize> {
        Vec::new()
    }

    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool {
        self.borrows.all_fit_in(part, whole)
    }

    fn layers_coerced_away(&self, read: &TypedExpr) -> usize {
        self.coerced.layers_coerced_away(read)
    }
}
