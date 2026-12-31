use super::lent_places::LentPlaces;
use super::searched_function::SearchedFunction;
use super::straight_path::StraightPath;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::loans::access::Move;
use crate::ownership::loans::loan_conflict::LoanConflict;
use crate::ownership::loans::loan_holder::LoanHolder;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::place_access::PlaceAccess;
use crate::types::{TypedBlock, TypedBodyItem, TypedExpr, TypedLambda};

pub struct MovedCaptures<'s, 'p>(pub &'s SearchedFunction<'s, 'p>);

impl<'p> MovedCaptures<'_, 'p> {
    pub fn found(&self) -> Vec<Diagnostic> {
        let returns_a_capture = (self.0.path.values.iter())
            .filter_map(|value| value.lambda_value())
            .any(|closure| Self::returned_capture(closure).is_some());
        if !returns_a_capture {
            return Vec::new();
        }
        (self.0.path.blocks.iter())
            .flat_map(|block| self.in_block(block))
            .collect()
    }

    fn in_block(&self, block: &'p TypedBlock) -> Vec<Diagnostic> {
        (block.items.iter().enumerate())
            .flat_map(|(position, item)| {
                let from_the_move = &block.items[position..];
                (StraightPath::through(item.expr()).values.into_iter())
                    .filter_map(TypedExpr::lambda_value)
                    .filter_map(Self::returned_capture)
                    .filter_map(move |moved| self.clash(&moved, from_the_move))
            })
            .collect()
    }

    fn returned_capture(closure: &TypedLambda) -> Option<PlaceAccess> {
        let returned = closure.body.tail()?;
        let place = LoanPlace::of(returned)?;
        let is_taken_whole = place == LoanPlace::whole(place.root())
            && (closure.facts.moved_capture_bindings()).contains(&place.root());
        is_taken_whole.then(|| PlaceAccess::new(place, &Move, returned.span))
    }

    fn clash(&self, moved: &PlaceAccess, from_the_move: &[TypedBodyItem]) -> Option<Diagnostic> {
        (from_the_move.iter().skip(1))
            .flat_map(|item| LentPlaces::uses_in(item.expr()))
            .find_map(|used| {
                let holder = used.access().place().root();
                let closure = (self.0.closure_named(holder))
                    .filter(|_| !Self::is_bound_in(from_the_move, holder))?;
                (self.0.places.owned_by(&self.0.binders(), closure).iter()).find_map(|lent| {
                    let conflict = LoanConflict::found(moved, lent, LoanHolder::Value(holder))?;
                    let conflict = conflict.used_later_at(Some(used.lent().span()));
                    Some(conflict.diagnostic(&self.0.program.bindings))
                })
            })
    }

    fn is_bound_in(items: &[TypedBodyItem], local: BindingId) -> bool {
        items.iter().any(|item| {
            matches!(item, TypedBodyItem::Let(binder, _) if binder.binding == local)
                || (item.expr().let_bindings()).any(|(binder, _)| binder.binding == local)
        })
    }
}
