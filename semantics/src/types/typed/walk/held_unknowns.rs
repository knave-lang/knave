use crate::types::ty::Type;

#[derive(Default)]
pub(in crate::types) struct HeldUnknowns {
    held: Vec<Type>,
}

impl HeldUnknowns {
    pub(in crate::types) fn add_open(&mut self, held: Type) {
        if !held.is_concrete() && !self.held.contains(&held) {
            self.held.push(held);
        }
    }

    pub(in crate::types) fn add_held_by_value(&mut self, held_type: &Type) {
        match held_type {
            Type::Var(_) | Type::Generic(_) => self.add_open(held_type.clone()),
            Type::Ref(_, referent) | Type::Mut(_, referent)
                if matches!(**referent, Type::Var(_) | Type::Generic(_)) => {}
            other => (other.parts().into_iter()).for_each(|part| self.add_held_by_value(part)),
        }
    }

    pub(in crate::types) fn add_held_behind_reference(&mut self, held_type: &Type) {
        if !matches!(held_type, Type::Var(_) | Type::Generic(_)) {
            self.add_held_by_value(held_type);
        }
    }

    pub(in crate::types) fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    pub(in crate::types) fn into_types(self) -> Vec<Type> {
        self.held
    }
}

#[cfg(test)]
mod tests {
    use super::HeldUnknowns;
    use crate::core::BindingId;
    use crate::types::ty::{Type, TypeVar};

    struct UnknownsFixture;

    impl UnknownsFixture {
        const OPTION: BindingId = BindingId::from_index(0);

        fn unknown() -> Type {
            Type::Var(TypeVar::new(0))
        }

        fn option_of(value: Type) -> Type {
            Type::Named(Self::OPTION, vec![value])
        }

        fn held_by_value(values: &[Type]) -> Vec<Type> {
            let mut held = HeldUnknowns::default();
            for value in values {
                held.add_held_by_value(value);
            }
            held.into_types()
        }

        fn held_behind_reference(value: &Type) -> Vec<Type> {
            let mut held = HeldUnknowns::default();
            held.add_held_behind_reference(value);
            held.into_types()
        }
    }

    #[test]
    fn an_unknown_held_twice_is_recorded_once() {
        let unknown = UnknownsFixture::unknown();
        let held = UnknownsFixture::held_by_value(&[unknown.clone(), unknown.clone()]);
        assert_eq!(held, [unknown]);
    }

    #[test]
    fn a_borrowed_option_holds_its_unknown() {
        let unknown = UnknownsFixture::unknown();
        let borrowed = Type::shared(UnknownsFixture::option_of(unknown.clone()));
        assert_eq!(UnknownsFixture::held_by_value(&[borrowed]), [unknown]);
    }

    #[test]
    fn only_what_a_rewritten_reference_stores_is_held_behind_it() {
        let unknown = UnknownsFixture::unknown();
        assert!(UnknownsFixture::held_behind_reference(&unknown).is_empty());
        let stored = UnknownsFixture::option_of(unknown.clone());
        assert_eq!(UnknownsFixture::held_behind_reference(&stored), [unknown]);
    }

    #[test]
    fn unknowns_are_empty_until_one_is_held() {
        let mut held = HeldUnknowns::default();
        assert!(held.is_empty());
        held.add_held_by_value(&UnknownsFixture::unknown());
        assert!(!held.is_empty());
    }
}
