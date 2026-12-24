use super::argument_move::ArgumentMove;
use super::borrow_holding_types::BorrowHoldingTypes;
use super::call_site::CallSite;
use super::closure_moves::ClosureMoves;
use super::expression_walk::ExpressionWalk;
use super::item_sources::ItemSources;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use super::signature_moves::SignatureMoves;
use super::type_moves::TypeMoves;
use super::type_parts::TypeParts;
use crate::ownership::call_ties::CalledSignature;
use crate::types::{Type, TypedLambda};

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

    pub fn argument_move(&self, position: usize) -> ArgumentMove {
        let moves = self.moves_to_result(position);
        if self.is_read_to_its_end(position) {
            ArgumentMove::Items(moves)
        } else if self.copies_references_out_of(position) {
            self.copied_from(moves)
        } else {
            ArgumentMove::Whole(moves)
        }
    }

    fn copied_from(&self, moves: PartMoves) -> ArgumentMove {
        if (self.result()).is_some_and(|result| self.makes_an_iterator(result)) {
            ArgumentMove::CopiedItems(moves)
        } else {
            ArgumentMove::CopiedReferences(moves)
        }
    }

    fn copies_references_out_of(&self, position: usize) -> bool {
        self.reaches_the_result_only_through_a_closure(position)
            && self.closure_over_each_item().is_some_and(|lambda| {
                let roots = self.walk.roots_of_the_result(lambda);
                (lambda.params.iter())
                    .all(|parameter| roots.copy_references_out_of(parameter.binding))
            })
    }

    fn reaches_the_result_only_through_a_closure(&self, position: usize) -> bool {
        (self.parameter(position).zip(self.result())).is_some_and(|(parameter, result)| {
            (TypeMoves::new(parameter, result).to_a_shared_part()).lose_everything()
        })
    }

    fn closure_over_each_item(&self) -> Option<&'w TypedLambda> {
        let ([_, Type::Function(_, taken, _)], [_, closure]) =
            (self.parameters(), self.site.arguments())
        else {
            return None;
        };
        matches!(taken[..], [Type::Generic(_)])
            .then(|| ItemSources::lambda_of(&closure.value, self.walk))?
    }

    fn moves_to_result(&self, position: usize) -> PartMoves {
        let (Some(parameter), Some(result)) = (self.parameter(position), self.result()) else {
            return PartMoves::spread();
        };
        match (&self.signature, parameter) {
            (CalledSignature::Emitted(_), _) => self.moves_as_emitted(parameter, result),
            (_, Type::Function(_, _, made))
                if self.makes_an_iterator(result) || self.gives_only_what_it_makes(position) =>
            {
                TypeMoves::new(made, result).to_a_known_part()
            }
            _ => self.moves_of_a_value(parameter, result),
        }
    }

    pub fn gives_only_what_it_makes(&self, position: usize) -> bool {
        let (CalledSignature::Template(_), Some(result), Some(Type::Function(_, _, made))) =
            (&self.signature, self.result(), self.parameter(position))
        else {
            return false;
        };
        let closure = &self.site.arguments()[position].value;
        !(self.walk.rules().borrow_holding_types()).can_keep_a_closure(result)
            && !(TypeMoves::new(made, result).to_a_shared_part()).lose_everything()
            && ItemSources::lambda_of(closure, self.walk).is_some()
    }

    fn is_read_to_its_end(&self, position: usize) -> bool {
        let holding = self.walk.rules().borrow_holding_types();
        let (Some(result), Type::Function(_, _, made)) = (self.result(), &self.site.callee().ty)
        else {
            return false;
        };
        (self.parameter(position)).is_some_and(|parameter| holding.is_iterator(parameter))
            && !holding.can_keep_a_closure(result)
            && !Self::holds_an_iterator(&TypeParts::of(made), holding)
    }

    fn holds_an_iterator(parts: &TypeParts<'_>, holding: &BorrowHoldingTypes<'_>) -> bool {
        holding.is_iterator(parts.ty())
            || (parts.inner().iter()).any(|inner| Self::holds_an_iterator(inner, holding))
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
    use super::{CallParts, CalledSignature, PartMoves, PartPlacement};
    use crate::ownership::every_borrow_kept::EveryBorrowKept;
    use crate::ownership::kept_borrows::KeptBorrows;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::body_walk::BodyWalk;
    use crate::ownership::loans::call_site::CallSite;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::whole_values_kept::WholeValuesKept;
    use crate::ownership::result_ties::ResultTies;
    use crate::types::PassedCall;

    struct PartsFixture {
        source: LambdaSource,
    }

    impl PartsFixture {
        const SOURCE: usize = 0;
        const CLOSURE: usize = 1;

        fn calling(call: &str) -> Self {
            Self {
                source: LambdaSource::new(&format!(
                    "(defn main ()\n  (local halves (vec (pair 1 2)))\n  (local made {call})\n  (println 1))"
                )),
            }
        }

        fn mapping() -> Self {
            Self::calling("(map (iter halves) (fn (half) half))")
        }

        fn are_told_apart(&self, kept: impl KeptBorrows + 'static) -> bool {
            self.read(kept, |parts| parts.is_some())
        }

        fn moves_from(&self, position: usize) -> PartMoves {
            self.read(EveryBorrowKept, |parts| {
                (parts.expect("the parts are told apart")).moves_to_result(position)
            })
        }

        fn moves_as_emitted_from(&self, position: usize) -> PartMoves {
            self.read(EveryBorrowKept, |parts| {
                let parts = parts.expect("the parts are told apart");
                let signature = CalledSignature::Emitted(parts.site.callee().ty.clone());
                CallParts { signature, ..parts }.moves_to_result(position)
            })
        }

        fn read<R>(
            &self,
            kept: impl KeptBorrows + 'static,
            read: impl FnOnce(Option<CallParts<'_, '_>>) -> R,
        ) -> R {
            let program = self.source.program();
            let rules = LoanRules::new(program, ResultTies::new(program), kept);
            let call = PassedCall::of(self.source.bound("made")).expect("the value is a call");
            let site = CallSite::new(call.callee, call.arguments, &rules);
            read(CallParts::told_apart(&site, &BodyWalk::new(&rules)))
        }
    }

    #[test]
    fn the_parts_of_a_call_are_told_apart_only_where_the_rules_tell_parts_apart() {
        let copied = PartsFixture::calling("(clone (pair 1 2))");
        assert!(copied.are_told_apart(EveryBorrowKept));
        assert!(!copied.are_told_apart(WholeValuesKept));
    }

    #[test]
    fn an_iterator_also_computes_with_what_its_closure_makes_items_from() {
        let moves = PartsFixture::mapping().moves_from(PartsFixture::SOURCE);
        let each = vec![PartPlacement::UNMOVED, PartPlacement::COMPUTING];
        assert_eq!(moves, each.into());
    }

    #[test]
    fn a_closure_gives_its_result_to_the_items_of_an_iterator() {
        let moves = PartsFixture::mapping().moves_from(PartsFixture::CLOSURE);
        assert_eq!(moves, PartMoves::unchanged());
    }

    #[test]
    fn a_result_that_is_no_iterator_does_not_compute_with_an_argument() {
        let chained = PartsFixture::calling("(then-some (get halves 0) (fn (half) (some half)))");
        let moves = chained.moves_from(PartsFixture::SOURCE);
        assert!(!moves.placements().any(PartPlacement::only_computes));
    }

    #[test]
    fn an_emitted_signature_does_not_say_what_only_computes() {
        let moves = PartsFixture::mapping().moves_as_emitted_from(PartsFixture::SOURCE);
        assert!(!moves.placements().any(PartPlacement::only_computes));
    }
}
