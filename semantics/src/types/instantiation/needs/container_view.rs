use crate::types::ty::Type;

pub(in crate::types::instantiation) struct ContainerView<'t> {
    passed: &'t Type,
    viewed: &'t Type,
}

impl<'t> ContainerView<'t> {
    pub(in crate::types::instantiation) fn new(passed: &'t Type, viewed: &'t Type) -> Self {
        Self { passed, viewed }
    }

    pub(in crate::types::instantiation) fn keeps_every_part(&self) -> bool {
        match (self.passed, self.viewed) {
            (Type::Ref(_, passed) | Type::Mut(_, passed), Type::Ref(_, viewed)) => {
                Self::new(passed, viewed).keeps_every_part()
            }
            (Type::Named(_, passed), Type::Named(_, viewed)) => passed == viewed,
            (passed, viewed) => passed == viewed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ContainerView;
    use crate::core::BindingId;
    use crate::types::ty::Type;

    struct ContainerFixture;

    impl ContainerFixture {
        fn list_of(part: Type) -> Type {
            Type::Named(BindingId::from_index(0), vec![part])
        }

        fn view_of(part: Type) -> Type {
            Type::Named(BindingId::from_index(1), vec![part])
        }
    }

    #[test]
    fn a_borrowed_container_keeps_its_parts_as_another_kind_of_container() {
        let list = ContainerFixture::list_of(Type::unit());
        let viewed = Type::shared(ContainerFixture::view_of(Type::unit()));
        for passed in [Type::shared(list.clone()), Type::mutable(list)] {
            assert!(ContainerView::new(&passed, &viewed).keeps_every_part());
        }
    }

    #[test]
    fn a_container_of_other_parts_does_not_keep_them() {
        let lent = Type::shared(Type::unit());
        let passed = Type::shared(ContainerFixture::list_of(lent));
        let viewed = Type::shared(ContainerFixture::view_of(Type::unit()));
        assert!(!ContainerView::new(&passed, &viewed).keeps_every_part());
    }

    #[test]
    fn a_reference_keeps_no_part_of_the_value_behind_it() {
        let (value, lent) = (Type::unit(), Type::shared(Type::unit()));
        assert!(ContainerView::new(&value, &value).keeps_every_part());
        assert!(!ContainerView::new(&lent, &value).keeps_every_part());
    }
}
