use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::item_sources::ItemSources;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use super::type_moves::TypeMoves;
use super::type_parts::TypeParts;
use crate::types::{Type, TypedExpr};

pub struct CallParts<'c, 'w> {
    walk: &'c dyn ExpressionWalk<'w>,
    site: &'c CallSite<'w>,
    parameters: &'c [Type],
    result: &'c Type,
}

impl<'c, 'w> CallParts<'c, 'w> {
    pub fn told_apart_in_the_result(
        site: &'c CallSite<'w>,
        walk: &'c dyn ExpressionWalk<'w>,
    ) -> Option<Self> {
        Self::told_apart(site, walk).filter(Self::reach_a_result_that_can_hold_a_borrow)
    }

    pub fn told_apart(site: &'c CallSite<'w>, walk: &'c dyn ExpressionWalk<'w>) -> Option<Self> {
        let Type::Function(_, passed, returned) = &site.callee().ty else {
            return None;
        };
        let are_apart = passed.iter().any(TypeParts::exist_in) || TypeParts::exist_in(returned);
        if !are_apart || !walk.rules().kept_borrows().parts_are_told_apart() {
            return None;
        }
        let declared = walk.rules().ties().declared(site.callee());
        let Type::Function(_, parameters, result) = declared.unwrap_or(&site.callee().ty) else {
            return None;
        };
        Some(Self {
            walk,
            site,
            parameters,
            result,
        })
    }

    pub fn moves_to_result(&self, position: usize) -> PartMoves {
        if self.are_joined_by_the_callee() {
            return PartMoves::spread();
        }
        let Some(parameter) = self.parameters.get(position) else {
            return PartMoves::spread();
        };
        if let Type::Function(_, _, item) = parameter
            && self.makes_an_iterator()
        {
            return TypeMoves::new(item, self.result).to_a_known_part();
        }
        self.moves_of_a_value(parameter)
    }

    pub fn moves_to_target(&self, value: usize, target: usize) -> PartMoves {
        if self.are_joined_by_the_callee() {
            return PartMoves::spread();
        }
        match (self.parameters.get(value), self.parameters.get(target)) {
            (Some(value), Some(target)) => TypeMoves::new(value, target).to_a_known_part(),
            _ => PartMoves::spread(),
        }
    }

    fn moves_of_a_value(&self, parameter: &Type) -> PartMoves {
        let direct = TypeMoves::new(parameter, self.result).to_a_possible_part();
        let called = self.through_closures(parameter);
        let computes =
            self.makes_an_iterator() && direct.lose_everything() && !called.lose_everything();
        let moves = direct.joined(called);
        if moves.lose_everything() {
            PartMoves::spread()
        } else if computes {
            moves.joined(PartPlacement::COMPUTING.into())
        } else {
            moves
        }
    }

    fn through_closures(&self, parameter: &Type) -> PartMoves {
        (self.parameters.iter().zip(self.site.arguments()))
            .filter_map(|(called, argument)| {
                self.through_a_closure(parameter, called, &argument.value)
            })
            .collect()
    }

    fn through_a_closure(
        &self,
        parameter: &Type,
        called: &Type,
        closure: &'w TypedExpr,
    ) -> Option<PartMoves> {
        let Type::Function(_, taken, made) = called else {
            return None;
        };
        let made = TypeMoves::new(made, self.result).to_a_possible_part();
        let given: Vec<PartMoves> = (taken.iter())
            .map(|taken| TypeMoves::new(parameter, taken).to_a_shared_part())
            .collect();
        if made.lose_everything() || given.iter().all(PartMoves::lose_everything) {
            return None;
        }
        let lambda = ItemSources::lambda_of(closure, self.walk)?;
        let facts = self.walk.facts_apart(lambda);
        let roots = facts.origins().item_roots();
        let moves = (given.iter().zip(&lambda.params))
            .map(|(given, bound)| made.after(&roots.parts_held_from(bound.binding).after(given)))
            .collect();
        Some(moves)
    }

    fn reach_a_result_that_can_hold_a_borrow(&self) -> bool {
        let Type::Function(_, _, returned) = &self.site.callee().ty else {
            return false;
        };
        (self.walk.rules().borrow_holding_types()).include(returned)
    }

    fn are_joined_by_the_callee(&self) -> bool {
        (self.walk.rules().ties()).shares_one_lifetime(self.site.callee())
    }

    fn makes_an_iterator(&self) -> bool {
        (self.walk.rules().borrow_holding_types()).is_iterator(self.result)
    }
}
