use super::template::ParsedTemplate;

pub struct PlaceholderOrder {
    positions: Vec<usize>,
}

impl PlaceholderOrder {
    pub fn of(template: &ParsedTemplate) -> Self {
        Self {
            positions: template.placeholders().collect(),
        }
    }

    pub fn holds(&self, argument: usize) -> bool {
        self.positions.contains(&argument)
    }

    pub fn repeats_or_reorders_arguments(&self) -> bool {
        (self.positions.windows(2)).any(|pair| pair[0] >= pair[1])
    }
}

#[cfg(test)]
mod tests {
    use super::PlaceholderOrder;
    use crate::core::ParsedTemplate;

    struct OrderFixture;

    impl OrderFixture {
        fn order(text: &str) -> PlaceholderOrder {
            PlaceholderOrder::of(&ParsedTemplate::parse(text).expect("a valid template"))
        }
    }

    #[test]
    fn holds_only_the_arguments_that_the_template_writes() {
        let order = OrderFixture::order("{1}");
        assert!(order.holds(1));
        assert!(!order.holds(0));
    }

    #[test]
    fn repeats_or_reorders_the_arguments_of_the_call() {
        assert!(OrderFixture::order("{0} + {0}").repeats_or_reorders_arguments());
        assert!(OrderFixture::order("{1} - {0}").repeats_or_reorders_arguments());
        assert!(!OrderFixture::order("{0} - {2}").repeats_or_reorders_arguments());
    }
}
