use super::argument_role::ArgumentRole;
use super::slice_place::SlicePlace;
use crate::core::{ParsedTemplate, Piece};

pub(super) struct ArgumentPlace;

impl ArgumentPlace {
    const BORROWING_METHODS: [&'static str; 9] = [
        "contains", "first", "get", "is_empty", "iter", "join", "last", "len", "windows",
    ];

    pub(super) fn of(template: &ParsedTemplate, argument: usize) -> SlicePlace {
        let pieces = template.pieces();
        pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| piece.is_placeholder_of(argument))
            .map(|(position, _)| Self::place_before(pieces.get(position + 1)))
            .max()
            .unwrap_or(SlicePlace::Inferred)
    }

    fn place_before(next: Option<&Piece>) -> SlicePlace {
        let Some(Piece::Literal(member)) = next else {
            return SlicePlace::Inferred;
        };
        let member = member.trim_start();
        match ArgumentRole::method_name(member) {
            Some(name) if Self::BORROWING_METHODS.contains(&name) => SlicePlace::BorrowingReceiver,
            _ => SlicePlace::Inferred,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentPlace;
    use crate::core::ParsedTemplate;
    use crate::emit::slice_place::SlicePlace;

    struct PlaceFixture;

    impl PlaceFixture {
        fn place_in(template: &str) -> SlicePlace {
            let template = ParsedTemplate::parse(template).expect("the template parses");
            ArgumentPlace::of(&template, 0)
        }
    }

    #[test]
    fn a_method_that_borrows_is_a_borrowing_receiver() {
        for method in ArgumentPlace::BORROWING_METHODS {
            let place = PlaceFixture::place_in(&format!("{{0}} .{method}()"));
            assert_eq!(place, SlicePlace::BorrowingReceiver, "{method}");
        }
    }

    #[test]
    fn every_other_use_needs_the_slice_itself() {
        for template in [
            "{0}",
            "Some({0})",
            "{0}{1}",
            "{0}[{1}]",
            "{0}.into_iter()",
            "{0}.max({1})",
            "{0}.clone()",
            "{0}.iter_owned()",
            "{0} == {1}",
            "({0}.len(), {0})",
            "none()",
        ] {
            let place = PlaceFixture::place_in(template);
            assert_eq!(place, SlicePlace::Inferred, "{template}");
        }
    }
}
