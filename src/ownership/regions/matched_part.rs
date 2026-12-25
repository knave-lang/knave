use crate::types::Type;

pub(super) struct MatchedPart<'t> {
    part: &'t Type,
    owner: &'t Type,
}

impl<'t> MatchedPart<'t> {
    pub(super) fn new(part: &'t Type, owner: &'t Type) -> Self {
        Self { part, owner }
    }

    pub(super) fn may_lend_its_owner(&self) -> bool {
        self.part.is_reference()
            && (!self.owner.contains(self.part)
                || Self::owns(self.owner.referent(), self.part.referent()))
    }

    fn owns(owner: &Type, part: &Type) -> bool {
        owner == part
            || matches!(owner, Type::Named(_, held) if held.iter().any(|held| Self::owns(held, part)))
    }
}

#[cfg(test)]
mod tests {
    use super::MatchedPart;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::Type;

    struct PartFixture;

    impl PartFixture {
        fn text() -> Type {
            Type::Primitive(PrimitiveType::Str)
        }

        fn lends(part: &Type, held: Vec<Type>) -> bool {
            let owner = Type::mutable(Type::Named(BindingId::from_index(1), held));
            MatchedPart::new(part, &owner).may_lend_its_owner()
        }
    }

    #[test]
    fn a_borrow_that_the_owner_holds_does_not_lend_it() {
        let borrowed = Type::shared(PartFixture::text());
        assert!(!PartFixture::lends(&borrowed, vec![borrowed.clone()]));
    }

    #[test]
    fn a_borrow_of_a_held_part_lends_the_owner() {
        let borrowed = Type::shared(PartFixture::text());
        let part = Type::shared(borrowed.clone());
        assert!(PartFixture::lends(&part, vec![borrowed]));
    }

    #[test]
    fn a_borrow_that_may_come_from_an_owned_part_lends_the_owner() {
        let borrowed = Type::shared(PartFixture::text());
        let held = vec![PartFixture::text(), borrowed.clone()];
        assert!(PartFixture::lends(&borrowed, held));
    }

    #[test]
    fn a_copied_part_does_not_lend_its_owner() {
        assert!(!PartFixture::lends(
            &PartFixture::text(),
            vec![PartFixture::text()]
        ));
    }
}
