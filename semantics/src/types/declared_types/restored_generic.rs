use crate::types::ty::{GenericId, Type};

pub struct RestoredGeneric {
    generic: GenericId,
}

impl RestoredGeneric {
    pub fn new(generic: GenericId) -> Self {
        Self { generic }
    }

    pub fn in_type(&self, implemented: &Type, declared: &Type) -> Type {
        if *declared == Type::Generic(self.generic) {
            return declared.clone();
        }
        if std::mem::discriminant(implemented) != std::mem::discriminant(declared) {
            return implemented.clone();
        }
        let mut declared = declared.parts().into_iter();
        implemented.map_parts(|part| match declared.next() {
            Some(declared) => self.in_type(part, declared),
            None => part.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RestoredGeneric;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::types::ty::{GenericId, Type};

    struct Restoration;

    impl Restoration {
        const CONCRETE: Type = Type::Primitive(PrimitiveType::I64);

        fn generic() -> Type {
            Type::Generic(GenericId::new(0))
        }

        fn restored(declared: &Type, implemented: &Type) -> Type {
            RestoredGeneric::new(GenericId::new(0)).in_type(implemented, declared)
        }

        fn function(part: &Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![part.clone()], Box::new(part.clone()))
        }

        fn named(parts: Vec<Type>) -> Type {
            Type::Named(BindingId::from_index(1), parts)
        }

        fn restores_inside(holding: impl Fn(Type) -> Type) -> bool {
            let declared = holding(Self::generic());
            Self::restored(&declared, &holding(Self::CONCRETE)) == declared
        }
    }

    #[test]
    fn restoring_a_generic_reaches_every_part_of_a_type() {
        assert!(Restoration::restores_inside(|part| part));
        assert!(Restoration::restores_inside(|part| Restoration::function(
            &part
        )));
        assert!(Restoration::restores_inside(Type::shared));
        assert!(Restoration::restores_inside(Type::mutable));
        assert!(Restoration::restores_inside(|part| Restoration::named(
            vec![part]
        )));
    }

    #[test]
    fn restoring_a_generic_keeps_parts_the_declaration_names() {
        let concrete = Restoration::CONCRETE;
        let other = Type::Generic(GenericId::new(1));
        assert_eq!(Restoration::restored(&other, &concrete), concrete);
    }

    #[test]
    fn a_type_of_another_shape_keeps_its_parts() {
        let implemented = Restoration::named(vec![Restoration::CONCRETE]);
        let declared = Type::shared(Restoration::generic());
        assert_eq!(Restoration::restored(&declared, &implemented), implemented);
    }

    #[test]
    fn a_part_that_the_declaration_lacks_stays() {
        let implemented = Restoration::named(vec![Restoration::CONCRETE, Type::unit()]);
        let declared = Restoration::named(vec![Restoration::generic()]);
        assert_eq!(
            Restoration::restored(&declared, &implemented),
            Restoration::named(vec![Restoration::generic(), Type::unit()])
        );
    }
}
