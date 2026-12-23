use super::piece::Piece;
use super::template::ParsedTemplate;

pub struct TemplatePlaceholders<'t> {
    template: &'t ParsedTemplate,
}

impl<'t> TemplatePlaceholders<'t> {
    const FIELD_READ: char = '.';

    pub fn of(template: &'t ParsedTemplate) -> Self {
        Self { template }
    }

    pub fn are_repeated_or_reordered(&self) -> bool {
        let order: Vec<usize> = self.template.placeholders().collect();
        order.windows(2).any(|pair| pair[0] >= pair[1])
    }

    pub fn are_read_by_field(&self) -> bool {
        match self.template.pieces() {
            [Piece::Placeholder { index: 0, .. }, Piece::Literal(read)] => {
                read.strip_prefix(Self::FIELD_READ).is_some_and(|field| {
                    field
                        .chars()
                        .all(|part| part.is_alphanumeric() || part == '_')
                })
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TemplatePlaceholders;
    use crate::core::ParsedTemplate;

    struct ArgumentsFixture;

    impl ArgumentsFixture {
        fn template(text: &str) -> ParsedTemplate {
            ParsedTemplate::parse(text).expect("the template parses")
        }

        fn are_bound(text: &str) -> bool {
            TemplatePlaceholders::of(&Self::template(text)).are_repeated_or_reordered()
        }

        fn are_read_by_field(text: &str) -> bool {
            TemplatePlaceholders::of(&Self::template(text)).are_read_by_field()
        }
    }

    #[test]
    fn a_repeated_placeholder_repeats_its_argument() {
        assert!(ArgumentsFixture::are_bound("{0} + {0}"));
    }

    #[test]
    fn a_later_placeholder_written_first_reorders_the_arguments() {
        assert!(ArgumentsFixture::are_bound("{1} + {0}"));
    }

    #[test]
    fn placeholders_in_order_repeat_and_reorder_nothing() {
        assert!(!ArgumentsFixture::are_bound("{0} + {1}"));
    }

    #[test]
    fn a_tuple_index_and_a_name_read_a_field() {
        assert!(ArgumentsFixture::are_read_by_field("{0}.1"));
        assert!(ArgumentsFixture::are_read_by_field("{0}.first_name"));
    }

    #[test]
    fn a_method_call_reads_no_field() {
        assert!(!ArgumentsFixture::are_read_by_field("{0}.len()"));
    }

    #[test]
    fn a_plain_argument_reads_no_field() {
        assert!(!ArgumentsFixture::are_read_by_field("{0}"));
        assert!(!ArgumentsFixture::are_read_by_field("{0} + 1"));
    }
}
