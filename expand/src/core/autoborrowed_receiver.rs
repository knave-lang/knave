use super::ParsedTemplate;

pub struct AutoborrowedReceiver<'t> {
    template: &'t ParsedTemplate,
}

impl<'t> AutoborrowedReceiver<'t> {
    const RECEIVER: usize = 0;

    pub fn of(template: &'t ParsedTemplate) -> Self {
        Self { template }
    }

    pub fn is(&self, argument: usize) -> bool {
        argument == Self::RECEIVER
            && self.template.receives(argument)
            && self.is_named_once(argument)
    }

    fn is_named_once(&self, argument: usize) -> bool {
        let uses = self
            .template
            .placeholders()
            .filter(|index| *index == argument);
        uses.count() == 1
    }
}

#[cfg(test)]
mod tests {
    use super::AutoborrowedReceiver;
    use crate::core::ParsedTemplate;

    struct ReceiverFixture;

    impl ReceiverFixture {
        fn autoborrows(text: &str, argument: usize) -> bool {
            let parsed = ParsedTemplate::parse(text).expect("a valid template");
            AutoborrowedReceiver::of(&parsed).is(argument)
        }
    }

    #[test]
    fn a_leading_receiver_named_once_is_autoborrowed() {
        for text in [
            "{0}.clone()",
            "{&0}.clone()",
            "*{0}.len()",
            "{0}.radius",
            "{0}.max({1})",
        ] {
            assert!(ReceiverFixture::autoborrows(text, 0), "{text}");
        }
    }

    #[test]
    fn a_receiver_named_twice_is_not_autoborrowed() {
        for text in ["({0}.clone(), {0}.clone()).0", "{0}.max({0})"] {
            assert!(!ReceiverFixture::autoborrows(text, 0), "{text}");
        }
    }

    #[test]
    fn a_receiver_after_the_first_argument_is_not_autoborrowed() {
        assert!(!ReceiverFixture::autoborrows("{1}.max({0})", 1));
    }

    #[test]
    fn an_argument_that_does_not_receive_is_not_autoborrowed() {
        for text in ["{&0}", "{0}", "f({0})"] {
            assert!(!ReceiverFixture::autoborrows(text, 0), "{text}");
        }
    }
}
