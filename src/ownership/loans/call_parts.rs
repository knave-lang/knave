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
    pub fn told_apart(site: &'c CallSite<'w>, walk: &'c dyn ExpressionWalk<'w>) -> Option<Self> {
        Self::are_apart_in(site, walk).then(|| Self::of(site, walk))
    }

    fn are_apart_in(site: &CallSite<'w>, walk: &dyn ExpressionWalk<'w>) -> bool {
        let Type::Function(_, passed, returned) = &site.callee().ty else {
            return false;
        };
        walk.rules().kept_borrows().parts_are_told_apart()
            && (passed.iter().any(TypeParts::exist_in) || TypeParts::exist_in(returned))
    }

    fn of(site: &'c CallSite<'w>, walk: &'c dyn ExpressionWalk<'w>) -> Self {
        let signature = (walk.rules().ties().signature_of(site.callee()))
            .unwrap_or(CalledSignature::Template(&site.callee().ty));
        Self {
            walk,
            site,
            signature,
        }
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
                _ => TypeMoves::new(value, target).to_a_known_part(),
            },
            _ => PartMoves::spread(),
        }
    }

    fn moves_as_emitted(&self, from: &Type, to: &Type) -> PartMoves {
        let holding = self.walk.rules().borrow_holding_types();
        (SignatureMoves::new(from, to, holding).placed()).joined(self.closures().between(from, to))
    }

    fn moves_of_a_value(&self, parameter: &Type, result: &Type) -> PartMoves {
        let direct = TypeMoves::new(parameter, result).to_a_possible_part();
        let called = self.closures().between(parameter, result);
        let computes = self.makes_an_iterator(result) && !called.lose_everything();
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

    fn makes_an_iterator(&self, result: &Type) -> bool {
        (self.walk.rules().borrow_holding_types()).is_iterator(result)
    }

    fn parameter(&self, position: usize) -> Option<&Type> {
        self.parameters().get(position)
    }

    fn parameters(&self) -> &[Type] {
        (self.signature.ty())
            .and_then(Type::parameters)
            .unwrap_or_default()
    }

    fn result(&self) -> Option<&Type> {
        match self.signature.ty() {
            Some(Type::Function(_, _, result)) => Some(result),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CallParts;
    use crate::ownership::every_borrow_kept::EveryBorrowKept;
    use crate::ownership::kept_borrows::KeptBorrows;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::body_walk::BodyWalk;
    use crate::ownership::loans::call_site::CallSite;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::whole_values_kept::WholeValuesKept;
    use crate::ownership::result_ties::ResultTies;
    use crate::types::PassedCall;

    struct PartsFixture;

    impl PartsFixture {
        fn are_told_apart(kept: impl KeptBorrows + 'static) -> bool {
            let source = LambdaSource::new(
                "(defn main ()\n  (local halves (clone (pair 1 2)))\n  (println (first halves)))",
            );
            let rules = LoanRules::new(source.program(), ResultTies::new(source.program()), kept);
            let call = PassedCall::of(source.bound("halves")).expect("the value is a call");
            let site = CallSite::new(call.callee, call.arguments, &rules);
            CallParts::told_apart(&site, &BodyWalk::new(&rules)).is_some()
        }
    }

    #[test]
    fn the_parts_of_a_call_are_told_apart_only_where_the_rules_tell_parts_apart() {
        assert!(PartsFixture::are_told_apart(EveryBorrowKept));
        assert!(!PartsFixture::are_told_apart(WholeValuesKept));
    }
}
