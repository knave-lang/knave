use std::ops::RangeInclusive;
use std::rc::Rc;

use super::bounded_edits::BoundedEdits;

pub struct SimilarName;

impl SimilarName {
    const LENGTH_PER_ALLOWED_EDIT: usize = 3;

    pub fn closest(target: &str, candidates: &[Rc<str>]) -> Option<Rc<str>> {
        let names = candidates.iter().map(Rc::as_ref);
        Self::closest_accepted(target, names, |_| true).map(Rc::from)
    }

    pub fn closest_accepted<'n>(
        target: &str,
        candidates: impl IntoIterator<Item = &'n str>,
        accepts: impl Fn(&str) -> bool,
    ) -> Option<&'n str> {
        let mut near = Self::near(target, candidates);
        near.sort_unstable();
        near.into_iter()
            .map(|(_, candidate)| candidate)
            .find(|candidate| accepts(candidate))
    }

    pub fn lengths_near(target: &str) -> RangeInclusive<usize> {
        let length = target.chars().count();
        let allowed_edits = Self::allowed_edits(length);
        length.saturating_sub(allowed_edits)..=length + allowed_edits
    }

    fn near<'n>(
        target: &str,
        candidates: impl IntoIterator<Item = &'n str>,
    ) -> Vec<(usize, &'n str)> {
        let length = target.chars().count();
        let allowed_edits = Self::allowed_edits(length);
        let lengths = Self::lengths_near(target);
        let shares_a_character = |distance: &usize| *distance < length;
        let mut edits = BoundedEdits::new(target, allowed_edits);
        candidates
            .into_iter()
            .filter(|candidate| *candidate != target)
            .filter(|candidate| lengths.contains(&candidate.chars().count()))
            .filter_map(|candidate| {
                let distance = edits.distance(candidate).filter(shares_a_character)?;
                Some((distance, candidate))
            })
            .collect()
    }

    fn allowed_edits(length: usize) -> usize {
        (length / Self::LENGTH_PER_ALLOWED_EDIT).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<Rc<str>> {
        list.iter().map(|name| Rc::from(*name)).collect()
    }

    #[test]
    fn suggests_a_name_one_edit_away() {
        let candidates = names(&["point-x", "point-y", "println"]);
        assert_eq!(
            SimilarName::closest("pointx", &candidates).as_deref(),
            Some("point-x")
        );
    }

    #[test]
    fn counts_swapped_letters_as_one_edit() {
        let candidates = names(&["width", "height"]);
        assert_eq!(
            SimilarName::closest("widht", &candidates).as_deref(),
            Some("width")
        );
    }

    #[test]
    fn suggests_nothing_for_a_name_sharing_no_character() {
        let candidates = names(&["x", "y"]);
        assert_eq!(SimilarName::closest("*", &candidates), None);
    }

    #[test]
    fn suggests_the_closest_accepted_name() {
        let closest =
            SimilarName::closest_accepted("widht", ["width", "wight"], |name| name != "width");
        assert_eq!(closest, Some("wight"));
    }

    #[test]
    fn breaks_a_tie_between_equally_close_names_by_their_order() {
        let candidates = names(&["mapb", "mapa"]);
        assert_eq!(
            SimilarName::closest("map", &candidates).as_deref(),
            Some("mapa")
        );
    }

    #[test]
    fn the_lengths_near_a_name_allow_one_edit_per_three_characters() {
        assert_eq!(SimilarName::lengths_near("missing12"), 6..=12);
        assert_eq!(SimilarName::lengths_near("x"), 0..=2);
    }

    #[test]
    fn suggests_nothing_when_every_name_is_far() {
        let candidates = names(&["defstruct", "println"]);
        assert_eq!(SimilarName::closest("area", &candidates), None);
    }
}
