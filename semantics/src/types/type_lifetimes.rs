use super::ty::{Lifetime, Type};
use crate::core::BindingId;

pub struct TypeLifetimes<'t> {
    ty: &'t Type,
}

impl<'t> TypeLifetimes<'t> {
    pub fn of(ty: &'t Type) -> Self {
        Self { ty }
    }

    pub fn all(&self) -> Vec<Lifetime> {
        match self.ty {
            Type::Function(..) => Vec::new(),
            _ => self.own_and_in_parts(Self::all),
        }
    }

    pub fn written_through_functions(&self) -> Vec<BindingId> {
        (self.all_through_functions().into_iter())
            .filter_map(|lifetime| match lifetime {
                Lifetime::Written(binding) => Some(binding),
                Lifetime::Elided => None,
            })
            .collect()
    }

    pub fn names_written(&self) -> bool {
        self.all()
            .into_iter()
            .any(|lifetime| matches!(lifetime, Lifetime::Written(_)))
    }

    fn all_through_functions(&self) -> Vec<Lifetime> {
        self.own_and_in_parts(Self::all_through_functions)
    }

    fn own_and_in_parts(&self, in_part: impl Fn(&Self) -> Vec<Lifetime>) -> Vec<Lifetime> {
        let own = match self.ty {
            Type::Ref(lifetime, _) | Type::Mut(lifetime, _) => Some(*lifetime),
            _ => None,
        };
        let parts = self.ty.parts().into_iter();
        let in_parts = parts.flat_map(|part| in_part(&Self::of(part)));
        own.into_iter().chain(in_parts).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::TypeLifetimes;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::{ClosureKind, Lifetime, Type};

    struct LifetimesFixture;

    impl LifetimesFixture {
        fn reference(lifetime: Lifetime) -> Type {
            Type::Ref(lifetime, Box::new(Type::Primitive(PrimitiveType::Str)))
        }
    }

    #[test]
    fn a_reference_with_a_written_lifetime_names_it() {
        let written = LifetimesFixture::reference(Lifetime::Written(BindingId::from_index(1)));
        assert!(TypeLifetimes::of(&written).names_written());
    }

    #[test]
    fn an_elided_reference_names_no_written_lifetime() {
        let elided = LifetimesFixture::reference(Lifetime::Elided);
        assert!(!TypeLifetimes::of(&elided).names_written());
    }

    #[test]
    fn a_written_lifetime_inside_a_function_type_is_written_through_it() {
        let written = BindingId::from_index(1);
        let function = Type::Function(
            ClosureKind::Fn,
            vec![LifetimesFixture::reference(Lifetime::Elided)],
            Box::new(LifetimesFixture::reference(Lifetime::Written(written))),
        );
        let borrowed = Type::Ref(Lifetime::Elided, Box::new(function));
        let lifetimes = TypeLifetimes::of(&borrowed);
        assert_eq!(lifetimes.written_through_functions(), vec![written]);
        assert!(!lifetimes.names_written());
    }
}
