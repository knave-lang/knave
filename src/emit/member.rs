use super::argument_role::ArgumentRole;

#[derive(Clone, Copy)]
pub(super) struct Member<'t> {
    text: &'t str,
}

impl<'t> Member<'t> {
    const METHOD_CALL_OPENERS: [char; 2] = ['(', ':'];

    pub(super) fn new(text: &'t str) -> Self {
        Self { text }
    }

    pub(super) fn owner_role(self) -> ArgumentRole {
        if self.method_name().is_some() {
            ArgumentRole::Receiver
        } else {
            ArgumentRole::FieldOwner
        }
    }

    pub(super) fn borrowed_owner_role(self) -> ArgumentRole {
        if self.method_name().is_some() {
            ArgumentRole::BorrowedReceiver
        } else {
            ArgumentRole::Borrowed
        }
    }

    pub(super) fn method_name(self) -> Option<&'t str> {
        let member = self.text.strip_prefix('.')?;
        let after_name = member
            .trim_start_matches(|character: char| character.is_alphanumeric() || character == '_');
        after_name
            .trim_start()
            .starts_with(Self::METHOD_CALL_OPENERS)
            .then(|| &member[..member.len() - after_name.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::Member;
    use crate::emit::argument_role::ArgumentRole;

    #[test]
    fn a_member_called_with_arguments_receives_a_method_call() {
        for text in [".len()", ".max(", ".max (", ".collect::<Vec<_>>()"] {
            let member = Member::new(text);
            assert_eq!(member.owner_role(), ArgumentRole::Receiver, "{text}");
        }
    }

    #[test]
    fn a_member_without_arguments_reads_a_field() {
        for text in [".radius", ".1", ".blank.then_some("] {
            let member = Member::new(text);
            assert_eq!(member.owner_role(), ArgumentRole::FieldOwner, "{text}");
        }
    }

    #[test]
    fn a_marked_owner_receives_only_a_method_call() {
        let called = Member::new(".len()").borrowed_owner_role();
        assert_eq!(called, ArgumentRole::BorrowedReceiver);
        let read = Member::new(".radius").borrowed_owner_role();
        assert_eq!(read, ArgumentRole::Borrowed);
    }
}
