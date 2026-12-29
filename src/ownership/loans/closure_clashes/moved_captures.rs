use super::lent_places::LentPlaces;
use super::searched_function::SearchedFunction;
use super::straight_path::StraightPath;
use crate::diagnostic::Diagnostic;
use crate::ownership::loans::access::Move;
use crate::ownership::loans::loan_conflict::LoanConflict;
use crate::ownership::loans::loan_holder::LoanHolder;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::place_access::PlaceAccess;
use crate::types::{TypedBlock, TypedBodyItem, TypedExpr, TypedLambda};

pub struct MovedCaptures<'s, 'p>(pub &'s SearchedFunction<'s, 'p>);

impl<'p> MovedCaptures<'_, 'p> {
    pub fn in_block(&self, block: &'p TypedBlock) -> Vec<Diagnostic> {
        if self.0.named.is_empty() {
            return Vec::new();
        }
        (block.items.iter().enumerate())
            .flat_map(|(position, item)| {
                let later = &block.items[position + 1..];
                (StraightPath::through(item.expr()).values.into_iter())
                    .filter_map(TypedExpr::lambda_value)
                    .filter_map(Self::returned_capture)
                    .filter_map(move |moved| self.clash(&moved, later))
            })
            .collect()
    }

    fn returned_capture(closure: &TypedLambda) -> Option<PlaceAccess> {
        let returned = closure.body.tail()?;
        let place = LoanPlace::of(returned)?;
        (closure.facts.moved_capture_bindings())
            .contains(&place.root())
            .then(|| PlaceAccess::new(place, &Move, returned.span))
    }

    fn clash(&self, moved: &PlaceAccess, later: &[TypedBodyItem]) -> Option<Diagnostic> {
        (later.iter())
            .flat_map(|item| LentPlaces::uses_in(item.expr()))
            .find_map(|used| {
                let holder = used.access().place().root();
                let closure = self.0.closure_named(holder)?;
                (self.0.places.owned_by(&self.0.binders, closure).iter()).find_map(|lent| {
                    let conflict = LoanConflict::found(moved, lent, LoanHolder::Value(holder))?;
                    let conflict = conflict.used_later_at(Some(used.lent().span()));
                    Some(conflict.diagnostic(&self.0.program.bindings))
                })
            })
    }
}
