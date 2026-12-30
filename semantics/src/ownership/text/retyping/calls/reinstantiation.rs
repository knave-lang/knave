use rustc_hash::FxHashMap;

use crate::ownership::text::retyping::decided_text::DecidedText;
use crate::types::{GenericId, Type};

#[derive(Default)]
pub struct Reinstantiation {
    bound: FxHashMap<GenericId, Type>,
}

impl Reinstantiation {
    pub fn new(bound: FxHashMap<GenericId, Type>) -> Self {
        Self { bound }
    }

    pub fn of(&self, declared: &Type, instantiated: &Type) -> Type {
        if let Some(settled) = self.settled(declared, instantiated) {
            return settled;
        }
        match (declared, instantiated) {
            (Type::Ref(_, declared), Type::Ref(lifetime, inner)) => {
                Type::Ref(*lifetime, Box::new(self.of(declared, inner)))
            }
            (Type::Mut(_, declared), Type::Mut(lifetime, inner)) => {
                Type::Mut(*lifetime, Box::new(self.of(declared, inner)))
            }
            (Type::Ref(_, declared) | Type::Mut(_, declared), _) => self.of(declared, instantiated),
            _ if declared.shares_head_with(instantiated) => self.parts(declared, instantiated),
            _ => instantiated.clone(),
        }
    }

    fn settled(&self, declared: &Type, instantiated: &Type) -> Option<Type> {
        if let Type::Generic(generic) = declared {
            return Some(self.bound.get(generic).unwrap_or(instantiated).clone());
        }
        if declared.without_written_lifetimes() == instantiated.without_written_lifetimes() {
            return Some(instantiated.clone());
        }
        let are_text =
            DecidedText::of(declared).is_some() && DecidedText::of(instantiated).is_some();
        are_text.then(|| declared.clone())
    }

    fn parts(&self, declared: &Type, instantiated: &Type) -> Type {
        let mut declared = declared.parts().into_iter();
        instantiated.map_parts(|part| match declared.next() {
            Some(declared) => self.of(declared, part),
            None => part.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::Reinstantiation;
    use crate::core::{ClosureKind, PrimitiveType};
    use crate::types::{GenericId, Type};

    const OWNED: Type = Type::Primitive(PrimitiveType::String);
    struct Call(Reinstantiation);

    impl Call {
        fn variable() -> GenericId {
            GenericId::new(0)
        }

        fn binding(text: Type) -> Self {
            let bound = FxHashMap::from_iter([(Self::variable(), text)]);
            Self(Reinstantiation::new(bound))
        }

        fn function(parameter: Type, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![parameter], Box::new(result))
        }
    }

    #[test]
    fn a_variable_takes_its_decided_type_at_each_position() {
        let declared = Call::function(
            Type::shared(Type::Generic(Call::variable())),
            Type::Generic(Call::variable()),
        );
        let instantiated = Call::function(Type::shared(OWNED), OWNED);
        assert_eq!(
            Call::binding(Type::str_ref())
                .0
                .of(&declared, &instantiated),
            Call::function(Type::shared(Type::str_ref()), Type::str_ref())
        );
    }

    #[test]
    fn a_text_position_that_a_signature_states_takes_the_signature() {
        let declared = Call::function(Type::str_ref(), Type::unit());
        let instantiated = Call::function(Type::shared(OWNED), Type::unit());
        assert_eq!(
            Call::binding(OWNED).0.of(&declared, &instantiated),
            declared
        );
    }

    #[test]
    fn a_variable_without_a_decision_keeps_its_instance() {
        let kept = Type::Primitive(PrimitiveType::I64);
        let other = Type::Generic(GenericId::new(1));
        assert_eq!(Call::binding(OWNED).0.of(&other, &kept), kept);
    }
}
