use rustc_hash::FxHashMap;

use super::replaced_locals::ReplacedLocals;
use crate::core::BindingId;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::point_index::PointIndex;
use crate::ownership::loans::value_use::ValueUse;

pub struct EndedValues {
    replaced: PointIndex<ValueUse>,
    first_bound: FxHashMap<BindingId, PointId>,
    repeated_heads: FxHashMap<PointId, PointId>,
}

impl EndedValues {
    pub fn new(
        replaced: ReplacedLocals,
        bound: &PointIndex<BindingId>,
        successors: &PointIndex<PointId>,
    ) -> Self {
        let mut first_bound = FxHashMap::default();
        for (point, binding) in bound.entries() {
            first_bound.entry(*binding).or_insert(point);
        }
        Self {
            replaced: replaced.indexed(bound.points()),
            first_bound,
            repeated_heads: (successors.entries())
                .map(|(point, next)| (point, *next))
                .filter(|(point, next)| next < point)
                .collect(),
        }
    }

    pub fn include(&self, binding: BindingId, point: PointId) -> bool {
        self.is_replaced(binding, point) || self.ends_with_a_turn(binding, point)
    }

    fn is_replaced(&self, binding: BindingId, point: PointId) -> bool {
        (self.replaced.at(point).iter()).any(|replaced| replaced.binding == binding)
    }

    fn ends_with_a_turn(&self, binding: BindingId, point: PointId) -> bool {
        let first_bound = self.first_bound.get(&binding);
        (self.repeated_heads.get(&point)).is_some_and(|head| first_bound > Some(head))
    }
}

#[cfg(test)]
mod tests {
    use super::{EndedValues, ReplacedLocals};
    use crate::core::BindingId;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::point_index::PointIndex;

    struct NestedLoops;

    impl NestedLoops {
        const OUTER_HEAD: usize = 1;
        const INNER_HEAD: usize = 3;
        const INNER_TURN: usize = 5;
        const OUTER_TURN: usize = 6;
        const POINTS: usize = 7;

        fn ended_at(turn: usize) -> Vec<usize> {
            let bindings = [0, 2, 4];
            let bound = (bindings.iter())
                .map(|point| (PointId::new(*point), Self::bound_at(*point)))
                .collect();
            let onward = (1..Self::POINTS).map(|next| (next - 1, next));
            let turns = [
                (Self::INNER_TURN, Self::INNER_HEAD),
                (Self::OUTER_TURN, Self::OUTER_HEAD),
            ];
            let links = (onward.chain(turns))
                .map(|(from, to)| (PointId::new(from), PointId::new(to)))
                .collect();
            let ended = EndedValues::new(
                ReplacedLocals::default(),
                &PointIndex::of(bound, Self::POINTS),
                &PointIndex::of(links, Self::POINTS),
            );
            (bindings.into_iter())
                .filter(|point| ended.include(Self::bound_at(*point), PointId::new(turn)))
                .collect()
        }

        fn bound_at(point: usize) -> BindingId {
            BindingId::from_index(u32::try_from(point).expect("a small point"))
        }
    }

    #[test]
    fn a_turn_ends_the_values_bound_in_its_own_loop() {
        assert_eq!(NestedLoops::ended_at(NestedLoops::INNER_TURN), [4]);
        assert_eq!(NestedLoops::ended_at(NestedLoops::OUTER_TURN), [2, 4]);
    }

    #[test]
    fn a_point_that_goes_on_ends_no_value() {
        assert!(NestedLoops::ended_at(NestedLoops::INNER_HEAD).is_empty());
    }
}
