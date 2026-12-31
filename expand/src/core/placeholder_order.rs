use super::access::Access;
use super::template::ParsedTemplate;

pub struct PlaceholderOrder {
    positions: Vec<usize>,
}

impl PlaceholderOrder {
    pub fn may_repeat_or_reorder_in(text: &str) -> bool {
        let positions: Vec<usize> = text
            .split('{')
            .skip(1)
            .filter_map(Self::index_at_the_start_of)
            .collect();
        Self { positions }.repeats_or_reorders_arguments()
    }

    fn index_at_the_start_of(text: &str) -> Option<usize> {
        let unborrowed = text.strip_prefix(Access::BORROW).unwrap_or(text);
        let index = unborrowed.strip_prefix(Access::OWNED).unwrap_or(unborrowed);
        let end = index.find(|letter: char| !letter.is_ascii_digit())?;
        index[..end].parse().ok()
    }

    pub fn of(template: &ParsedTemplate) -> Self {
        Self {
            positions: template.placeholders().collect(),
        }
    }

    pub fn repeats_or_reorders_arguments(&self) -> bool {
        (self.positions.windows(2)).any(|pair| pair[0] >= pair[1])
    }
}

#[cfg(test)]
mod tests {
    use super::PlaceholderOrder;
    use crate::core::ParsedTemplate;

    #[test]
    fn a_text_that_may_repeat_or_reorder_holds_each_one_that_does() {
        for (text, repeats_or_reorders) in [
            ("{0}.push({1})", false),
            ("{0}.len()", false),
            ("{1}.push({0})", true),
            ("({0}, {&0})", true),
            ("({owned 1}, {0})", true),
            ("{0}.max({1}).min({0})", true),
            ("{{ 7 }}.max({0}, 3)", false),
            ("crate::rt::convert::<{target}>({0}, {1})", false),
        ] {
            let parsed = ParsedTemplate::parse(text).expect("the text is a template");
            let order = PlaceholderOrder::of(&parsed);
            assert_eq!(
                order.repeats_or_reorders_arguments(),
                repeats_or_reorders,
                "{text}"
            );
            assert_eq!(
                PlaceholderOrder::may_repeat_or_reorder_in(text),
                repeats_or_reorders,
                "{text}"
            );
        }
    }
}
