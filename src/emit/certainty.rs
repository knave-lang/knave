#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Certainty {
    Name,
    Closure,
    Expression,
    Literal,
    Unfixed,
}

impl Certainty {
    pub(super) fn position_of_the_surest(
        candidates: impl Iterator<Item = (usize, Self)>,
    ) -> Option<usize> {
        candidates
            .min_by_key(|(_, certainty)| *certainty)
            .map(|(position, _)| position)
    }
}
