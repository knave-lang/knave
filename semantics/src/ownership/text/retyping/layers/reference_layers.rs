use crate::ownership::text::retyping::decided_text::DecidedText;
use crate::types::Type;

pub struct ReferenceLayers;

impl ReferenceLayers {
    pub fn restored(decided: &Type, actual: &Type) -> Type {
        if DecidedText::of(decided).is_some() && DecidedText::of(actual).is_some() {
            return Self::held(decided, actual).without_written_lifetimes();
        }
        match (decided, actual) {
            (Type::Ref(lifetime, decided), Type::Ref(_, actual)) => {
                Type::Ref(*lifetime, Box::new(Self::restored(decided, actual)))
            }
            (Type::Named(..), Type::Named(..)) if decided.shares_head_with(actual) => {
                let mut actual = actual.parts().into_iter();
                decided.map_parts(|part| Self::restored(part, actual.next().unwrap_or(part)))
            }
            _ => decided.clone(),
        }
    }

    fn held<'t>(decided: &'t Type, actual: &'t Type) -> &'t Type {
        let same_text = decided.innermost_referent() == actual.innermost_referent();
        if same_text { actual } else { decided }
    }
}

#[cfg(test)]
mod tests {
    use super::ReferenceLayers;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::Type;

    const OWNED: Type = Type::Primitive(PrimitiveType::String);

    struct Holder;

    impl Holder {
        fn of(parts: Vec<Type>) -> Type {
            Type::Named(BindingId::from_index(1), parts)
        }
    }

    #[test]
    fn a_part_takes_the_layers_of_the_same_text() {
        let lent = Holder::of(vec![Type::shared(OWNED)]);
        assert_eq!(
            ReferenceLayers::restored(&Holder::of(vec![OWNED]), &lent),
            lent
        );
    }

    #[test]
    fn a_part_keeps_its_decided_text_over_another_text() {
        let views = Holder::of(vec![Type::str_ref()]);
        assert_eq!(
            ReferenceLayers::restored(&Holder::of(vec![OWNED]), &views),
            Holder::of(vec![OWNED])
        );
    }

    #[test]
    fn a_part_that_the_actual_type_lacks_stays_as_decided() {
        let decided = Holder::of(vec![OWNED, OWNED]);
        assert_eq!(
            ReferenceLayers::restored(&decided, &Holder::of(vec![OWNED])),
            decided
        );
    }
}
