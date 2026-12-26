use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::closure_identity::ClosureIdentity;
use super::returned_closure::ReturnedClosure;

type ReturnedPair = [*const (); 2];

#[derive(Default)]
pub struct ClosureComparison {
    differences: FxHashMap<ReturnedPair, bool>,
}

impl ClosureComparison {
    pub fn finds_conflict<'p>(
        &mut self,
        first: &ClosureIdentity<'p>,
        second: &ClosureIdentity<'p>,
    ) -> bool {
        self.finds_difference(first, second) && !first.joins_as_a_pointer(second)
    }

    pub fn joined<'p>(
        &mut self,
        first: &ClosureIdentity<'p>,
        second: &ClosureIdentity<'p>,
    ) -> ClosureIdentity<'p> {
        match (first, second) {
            _ if !self.finds_difference(first, second) => first.clone(),
            (ClosureIdentity::FunctionPointer | ClosureIdentity::ChangingFunction(_), _)
            | (_, ClosureIdentity::FunctionPointer | ClosureIdentity::ChangingFunction(_)) => {
                ClosureIdentity::FunctionPointer
            }
            (ClosureIdentity::StoredFunction, _) | (_, ClosureIdentity::StoredFunction) => {
                ClosureIdentity::StoredFunction
            }
            _ => ClosureIdentity::PlainFunction,
        }
    }

    pub fn finds_difference<'p>(
        &mut self,
        first: &ClosureIdentity<'p>,
        second: &ClosureIdentity<'p>,
    ) -> bool {
        use ClosureIdentity::{
            BorrowedFunction, ChangingFunction, ClosureParameter, Literal, NamedFunction,
            Parameter, Returned,
        };
        match (first, second) {
            (BorrowedFunction | ClosureParameter(_), BorrowedFunction | ClosureParameter(_)) => {
                false
            }
            (NamedFunction(function), NamedFunction(other))
            | (ChangingFunction(function), ChangingFunction(other)) => function != other,
            (Literal(literal), Literal(other)) => !literal.is_same_closure(other),
            (Parameter(parameter), Parameter(other)) => parameter != other,
            (Returned(returned), Returned(other)) => self.tells_apart(returned, other),
            _ => true,
        }
    }

    fn tells_apart<'p>(
        &mut self,
        first: &Rc<ReturnedClosure<ClosureIdentity<'p>>>,
        second: &Rc<ReturnedClosure<ClosureIdentity<'p>>>,
    ) -> bool {
        if Rc::ptr_eq(first, second) {
            return false;
        }
        let pair = [first, second].map(|returned| Rc::as_ptr(returned).cast());
        if let Some(known) = self.differences.get(&pair) {
            return *known;
        }
        let differs =
            first.is_distinct_from(second, |passed, other| self.finds_conflict(passed, other));
        self.differences.insert(pair, differs);
        differs
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashMap;

    use super::ClosureComparison;
    use crate::core::BindingId;
    use crate::ownership::arm_closures::closure_identity::ClosureIdentity;
    use crate::ownership::arm_closures::returned_closure::ReturnedClosure;

    struct SharedClosures;

    impl SharedClosures {
        const DEPTH_THAT_NO_WALK_OF_EVERY_PATH_FINISHES: usize = 64;

        fn chain_from(start: ClosureIdentity<'static>) -> ClosureIdentity<'static> {
            (0..Self::DEPTH_THAT_NO_WALK_OF_EVERY_PATH_FINISHES).fold(start, |passed, _| {
                Self::returned(vec![Some(passed.clone()), Some(passed)])
            })
        }

        fn returned(passed: Vec<Option<ClosureIdentity<'static>>>) -> ClosureIdentity<'static> {
            ClosureIdentity::Returned(Rc::new(ReturnedClosure::new(
                BindingId::from_index(0),
                FxHashMap::default(),
                passed,
            )))
        }
    }

    #[test]
    fn two_chains_that_share_their_functions_compare_each_level_once() {
        let mut comparison = ClosureComparison::default();
        let [first, second] =
            [(); 2].map(|()| SharedClosures::chain_from(ClosureIdentity::PlainFunction));
        assert!(!comparison.finds_conflict(&first, &second));
        assert_eq!(
            comparison.differences.len(),
            SharedClosures::DEPTH_THAT_NO_WALK_OF_EVERY_PATH_FINISHES
        );
    }

    #[test]
    fn a_chain_beside_itself_compares_no_level() {
        let mut comparison = ClosureComparison::default();
        let shared = SharedClosures::chain_from(ClosureIdentity::PlainFunction);
        assert!(!comparison.finds_conflict(&shared, &shared.clone()));
        assert!(comparison.differences.is_empty());
    }

    #[test]
    fn two_chains_that_start_with_different_functions_conflict() {
        let [first, second] = [0, 1].map(|index| {
            SharedClosures::chain_from(ClosureIdentity::Parameter(BindingId::from_index(index)))
        });
        assert!(ClosureComparison::default().finds_conflict(&first, &second));
    }
}
