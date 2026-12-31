#[derive(Debug)]
pub(super) enum Refused<Typing, Ownership> {
    Typing(Typing),
    Ownership(Ownership),
}

impl<Typing, Ownership> Refused<Typing, Ownership> {
    pub(super) fn unless_only_typed_in(self, later: Self) -> Self {
        match (&self, &later) {
            (Self::Typing(_), Self::Ownership(_)) => later,
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Refused;

    type RefusedAttempt = Refused<&'static str, &'static str>;

    #[test]
    fn an_ownership_refusal_replaces_an_earlier_typing_refusal() {
        let kept =
            RefusedAttempt::Typing("earlier").unless_only_typed_in(Refused::Ownership("later"));
        assert!(matches!(kept, Refused::Ownership("later")));
    }

    #[test]
    fn a_typing_refusal_replaces_no_earlier_refusal() {
        let typing =
            RefusedAttempt::Typing("earlier").unless_only_typed_in(Refused::Typing("later"));
        let ownership =
            RefusedAttempt::Ownership("earlier").unless_only_typed_in(Refused::Typing("later"));
        assert!(matches!(typing, Refused::Typing("earlier")));
        assert!(matches!(ownership, Refused::Ownership("earlier")));
    }

    #[test]
    fn an_ownership_refusal_stands_beside_a_later_one() {
        let kept =
            RefusedAttempt::Ownership("earlier").unless_only_typed_in(Refused::Ownership("later"));
        assert!(matches!(kept, Refused::Ownership("earlier")));
    }
}
