use super::argument_role::ArgumentRole;
use super::member::Member;
use crate::core::{AutoborrowedReceiver, ParsedTemplate, Piece};

pub(super) struct ReceiverRole<'t> {
    template: &'t ParsedTemplate,
}

impl<'t> ReceiverRole<'t> {
    pub(super) fn of(template: &'t ParsedTemplate) -> Self {
        Self { template }
    }

    pub(super) fn at(&self, argument: usize) -> Option<ArgumentRole> {
        if !AutoborrowedReceiver::of(self.template).is(argument) {
            return None;
        }
        let member = self.member_after(argument)?;
        Some(if self.template.borrows(argument) {
            member.borrowed_owner_role()
        } else {
            member.owner_role()
        })
    }

    fn member_after(&self, argument: usize) -> Option<Member<'t>> {
        let mut pieces = self.template.pieces().iter();
        pieces.find(|piece| piece.is_placeholder_of(argument))?;
        match pieces.next()? {
            Piece::Literal(text) => Some(Member::new(text)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ReceiverRole;
    use crate::core::ParsedTemplate;
    use crate::emit::argument_role::ArgumentRole;

    struct ReceiverFixture;

    impl ReceiverFixture {
        fn role(text: &str) -> Option<ArgumentRole> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            ReceiverRole::of(&template).at(0)
        }
    }

    #[test]
    fn a_marker_states_that_the_method_borrows_its_receiver() {
        for (text, role) in [
            ("{0}.len()", ArgumentRole::Receiver),
            ("{&0}.len()", ArgumentRole::BorrowedReceiver),
            (
                "crate::rt::length({&0}.len())",
                ArgumentRole::BorrowedReceiver,
            ),
        ] {
            assert_eq!(ReceiverFixture::role(text), Some(role), "{text}");
        }
    }

    #[test]
    fn an_argument_that_does_not_receive_has_no_receiver_role() {
        for text in ["{&0} < {&1}", "f({0})"] {
            assert_eq!(ReceiverFixture::role(text), None, "{text}");
        }
    }
}
