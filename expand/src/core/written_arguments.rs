use super::template::ParsedTemplate;

pub struct WrittenArguments {
    positions: Vec<usize>,
}

impl WrittenArguments {
    pub fn of(template: &ParsedTemplate) -> Self {
        Self {
            positions: template.placeholders().collect(),
        }
    }

    pub fn hold(&self, argument: usize) -> bool {
        self.positions.contains(&argument)
    }

    pub fn repeat_or_change_order(&self) -> bool {
        self.positions.windows(2).any(|pair| pair[0] >= pair[1])
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenArguments;
    use crate::core::ParsedTemplate;

    struct WrittenFixture;

    impl WrittenFixture {
        fn arguments(text: &str) -> WrittenArguments {
            WrittenArguments::of(&ParsedTemplate::parse(text).expect("a valid template"))
        }
    }

    #[test]
    fn hold_only_the_arguments_that_the_template_writes() {
        let written = WrittenFixture::arguments("{1}");
        assert!(written.hold(1));
        assert!(!written.hold(0));
    }

    #[test]
    fn repeat_or_change_the_order_of_the_call() {
        assert!(WrittenFixture::arguments("{0} + {0}").repeat_or_change_order());
        assert!(WrittenFixture::arguments("{1} - {0}").repeat_or_change_order());
        assert!(!WrittenFixture::arguments("{0} - {2}").repeat_or_change_order());
    }
}
