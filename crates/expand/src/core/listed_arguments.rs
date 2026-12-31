use rustc_hash::{FxHashMap, FxHashSet};

use super::access::Access;
use super::piece::Piece;
use super::template::ParsedTemplate;

pub(super) struct ListedArguments;

impl ListedArguments {
    const SEPARATOR: char = ',';
    const OPENING: char = '[';
    const CLOSING: char = ']';
    const PADDING: char = ' ';

    pub(super) fn of(template: &ParsedTemplate) -> FxHashSet<usize> {
        let mut uses: FxHashMap<usize, usize> = FxHashMap::default();
        for argument in template.placeholders() {
            *uses.entry(argument).or_default() += 1;
        }
        template
            .pieces()
            .windows(3)
            .filter_map(Self::listed)
            .filter(|argument| uses[argument] == 1)
            .collect()
    }

    fn listed(neighbors: &[Piece]) -> Option<usize> {
        let [
            Piece::Literal(before),
            Piece::Placeholder {
                index,
                access: Access::Passed,
                conversion: None,
            },
            Piece::Literal(after),
        ] = neighbors
        else {
            return None;
        };
        let starts_an_item = before
            .trim_end_matches(Self::PADDING)
            .ends_with([Self::OPENING, Self::SEPARATOR]);
        let ends_an_item = after
            .trim_start_matches(Self::PADDING)
            .starts_with([Self::SEPARATOR, Self::CLOSING]);
        (starts_an_item && ends_an_item).then_some(*index)
    }
}

#[cfg(test)]
mod tests {
    use super::ListedArguments;
    use crate::core::ParsedTemplate;
    use crate::core::argument_passing::ArgumentPassing;

    struct ListFixture;

    impl ListFixture {
        fn listed(text: &str) -> Vec<usize> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let mut listed: Vec<usize> = ListedArguments::of(&template).into_iter().collect();
            listed.sort_unstable();
            listed
        }
    }

    #[test]
    fn each_whole_item_of_a_list_is_listed() {
        for text in ["vec![{0}, {1}, {2}]", "[{0}, {1} , {2}]"] {
            assert_eq!(ListFixture::listed(text), [0, 1, 2], "{text}");
        }
    }

    #[test]
    fn an_argument_that_is_part_of_an_item_or_marked_is_not_listed() {
        for text in [
            "[&{0}]",
            "[{0}.len()]",
            "[{0} + 1]",
            "[{&0}]",
            "[{owned 0}]",
            "[{index 0}]",
            "[{0}; 2]",
            "-({0})",
            "{0}",
            "1 + //,\n{0}, 2",
        ] {
            assert_eq!(ListFixture::listed(text), [0; 0], "{text}");
        }
    }

    #[test]
    fn an_argument_that_the_text_uses_twice_is_not_listed() {
        assert_eq!(ListFixture::listed("[{0}, {1}, {0}]"), [1]);
    }

    #[test]
    fn a_listed_argument_passes_alike_whatever_holds_the_list() {
        let list = ParsedTemplate::parse("[{0}]").expect("a valid template");
        for text in [
            "f(1, {0}, 2)",
            "{1}[{0}]",
            "&mut {1}[{0}]",
            "{1}[{0}] = 2",
            "-{1}[{0}]",
            "{1}[{0}].len()",
        ] {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            assert_eq!(ListFixture::listed(text), [0], "{text}");
            assert_eq!(
                ArgumentPassing::of(&template, 0),
                ArgumentPassing::of(&list, 0),
                "{text}"
            );
        }
    }
}
