use super::arrival::Arrival;
use super::demand::Demand;

pub(super) struct PartSequence {
    order: Vec<usize>,
    bound: Vec<usize>,
}

impl PartSequence {
    pub(super) fn as_written(count: usize) -> Self {
        Self::passed((0..count).collect())
    }

    pub(super) fn passed(order: Vec<usize>) -> Self {
        Self {
            order,
            bound: Vec::new(),
        }
    }

    pub(super) fn bound(order: Vec<usize>, bound: Vec<usize>) -> Self {
        Self { order, bound }
    }

    pub(super) fn ranked(&self, demands: Vec<Demand>) -> Vec<Demand> {
        (demands.into_iter().enumerate())
            .map(|(position, demand)| {
                let ranked =
                    (demand.arrivals()).resolved(|arrival| self.ranked_arrival(position, arrival));
                demand.arriving(if self.bound.contains(&position) {
                    ranked.no_earlier_than(Arrival::Beside(self.join_of(position)))
                } else {
                    ranked
                })
            })
            .collect()
    }

    pub(super) fn arranged<T: Copy>(&self, parts: &[T]) -> Vec<T> {
        self.order.iter().map(|position| parts[*position]).collect()
    }

    pub(super) fn last(&self) -> Arrival {
        Arrival::Beside(self.order.len() - 1)
    }

    fn ranked_arrival(&self, position: usize, arrival: Arrival) -> Arrival {
        match arrival {
            Arrival::Beside(other) if self.rank(other) < self.rank(position) => Arrival::Now,
            Arrival::Beside(other) => Arrival::Beside(self.rank(other)),
            arrival => arrival,
        }
    }

    fn join_of(&self, position: usize) -> usize {
        (self.order.iter())
            .rposition(|other| *other <= position || self.bound.contains(other))
            .expect("a bound part is a part of its sequence")
    }

    fn rank(&self, position: usize) -> usize {
        (self.order.iter())
            .position(|other| *other == position)
            .expect("a part of the sequence has a rank")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SequenceFixture;

    impl SequenceFixture {
        fn arrivals(sequence: &PartSequence, arrival: Arrival) -> Vec<Arrival> {
            let demands = vec![Demand::OPEN.arriving(arrival); 3];
            (sequence.ranked(demands).into_iter())
                .map(|demand| demand.arrivals().settled())
                .collect()
        }
    }

    #[test]
    fn a_written_sequence_keeps_its_order() {
        let sequence = PartSequence::as_written(3);
        assert_eq!(sequence.arranged(&["a", "b", "c"]), ["a", "b", "c"]);
        assert_eq!(
            SequenceFixture::arrivals(&sequence, Arrival::Beside(1)),
            [Arrival::Beside(1), Arrival::Beside(1), Arrival::Now]
        );
    }

    #[test]
    fn a_part_waits_only_for_a_part_that_rust_types_later() {
        let sequence = PartSequence::passed(vec![2, 0, 1]);
        assert_eq!(sequence.arranged(&["a", "b", "c"]), ["c", "a", "b"]);
        assert_eq!(
            SequenceFixture::arrivals(&sequence, Arrival::Beside(2)),
            [Arrival::Now, Arrival::Now, Arrival::Beside(0)]
        );
    }

    #[test]
    fn a_part_that_waits_for_itself_keeps_its_moment() {
        let sequence = PartSequence::passed(vec![1, 0, 2]);
        assert_eq!(
            SequenceFixture::arrivals(&sequence, Arrival::Completed),
            [Arrival::Completed; 3]
        );
        assert_eq!(sequence.last(), Arrival::Beside(2));
    }

    #[test]
    fn a_bound_part_meets_its_type_where_the_call_passes_it() {
        let sequence = PartSequence::bound(vec![0, 2, 1], vec![0, 2]);
        assert_eq!(
            SequenceFixture::arrivals(&sequence, Arrival::Now),
            [Arrival::Beside(1), Arrival::Now, Arrival::Beside(2)]
        );
    }
}
