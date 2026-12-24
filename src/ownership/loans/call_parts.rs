use super::call_site::CallSite;
use super::closure_moves::ClosureMoves;
use super::expression_walk::ExpressionWalk;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use super::signature_moves::SignatureMoves;
use super::type_moves::TypeMoves;
use super::type_parts::TypeParts;
use crate::ownership::call_ties::CalledSignature;
use crate::types::Type;

pub struct CallParts<'c, 'w> {
    walk: &'c dyn ExpressionWalk<'w>,
    site: &'c CallSite<'w>,
    signature: CalledSignature<'c>,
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
        let signature = (walk.rules().ties().signature_of(site.callee()))
            .unwrap_or(CalledSignature::Template(&site.callee().ty));
        Some(Self {
            walk,
            site,
            signature,
        })
    }

    pub fn moves_to_result(&self, position: usize) -> PartMoves {
        let (Some(parameter), Some(result)) = (self.parameter(position), self.result()) else {
            return PartMoves::spread();
        };
        match (&self.signature, parameter) {
            (CalledSignature::Emitted(_), _) => self.moves_as_emitted(parameter, result),
            (_, Type::Function(_, _, item)) if self.makes_an_iterator(result) => {
                TypeMoves::new(item, result).to_a_known_part()
            }
            _ => self.moves_of_a_value(parameter, result),
        }
    }

    pub fn moves_to_target(&self, value: usize, target: usize) -> PartMoves {
        match (self.parameter(value), self.parameter(target)) {
            (Some(value), Some(target)) => match self.signature {
                CalledSignature::Emitted(_) => self.moves_as_emitted(value, target.referent()),
                CalledSignature::Template(_) => TypeMoves::new(value, target).to_a_known_part(),
            },
            _ => PartMoves::spread(),
        }
    }

    fn moves_as_emitted(&self, from: &Type, to: &Type) -> PartMoves {
        let holding = self.walk.rules().borrow_holding_types();
        let moves = (SignatureMoves::new(from, to, holding).placed())
            .joined(self.closures().between(from, to));
        if moves.lose_everything() {
            PartMoves::spread()
        } else {
            moves
        }
    }

    fn moves_of_a_value(&self, parameter: &Type, result: &Type) -> PartMoves {
        let direct = TypeMoves::new(parameter, result).to_a_possible_part();
        let called = self.closures().between(parameter, result);
        let computes =
            self.makes_an_iterator(result) && direct.lose_everything() && !called.lose_everything();
        let moves = direct.joined(called);
        if moves.lose_everything() {
            PartMoves::spread()
        } else if computes {
            moves.joined(PartPlacement::COMPUTING.into())
        } else {
            moves
        }
    }

    fn closures(&self) -> ClosureMoves<'_, 'w> {
        ClosureMoves::new(self.walk, self.parameters(), self.site.arguments())
    }

    fn reach_a_result_that_can_hold_a_borrow(&self) -> bool {
        let Type::Function(_, _, returned) = &self.site.callee().ty else {
            return false;
        };
        (self.walk.rules().borrow_holding_types()).include(returned)
    }

    fn makes_an_iterator(&self, result: &Type) -> bool {
        (self.walk.rules().borrow_holding_types()).is_iterator(result)
    }

    fn parameter(&self, position: usize) -> Option<&Type> {
        self.parameters().get(position)
    }

    fn parameters(&self) -> &[Type] {
        self.signature.ty().parameters().unwrap_or_default()
    }

    fn result(&self) -> Option<&Type> {
        match self.signature.ty() {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }
}
