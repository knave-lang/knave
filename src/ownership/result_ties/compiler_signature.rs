use crate::types::{GenericId, SyntheticTemplate, Type};

pub struct CompilerSignature<'t> {
    template: &'static SyntheticTemplate,
    lender: &'t Type,
    result: &'t Type,
}

impl CompilerSignature<'_> {
    pub fn of(template: &'static SyntheticTemplate, function: &Type) -> Option<Type> {
        let Type::Function(kind, parameters, result) = function else {
            return None;
        };
        let signature = CompilerSignature {
            template,
            lender: parameters.first()?,
            result,
        };
        let (parameters, result) = signature.generalized()?;
        Some(Type::Function(*kind, parameters, Box::new(result)))
    }

    fn generalized(&self) -> Option<(Vec<Type>, Type)> {
        match *self.template {
            SyntheticTemplate::MAP_UPDATE => self.updated(),
            SyntheticTemplate::COPY_OUT_OF_OPTION => self.copied_out(),
            _ => self.read(),
        }
    }

    fn updated(&self) -> Option<(Vec<Type>, Type)> {
        let (map, parts) = Self::with_generic_arguments(self.lender)?;
        let key = parts.into_iter().next()?;
        Some((vec![map.clone(), key], map))
    }

    fn copied_out(&self) -> Option<(Vec<Type>, Type)> {
        let (copied, parts) = Self::with_generic_arguments(self.lender)?;
        let lent = Self::holding(self.lender, Self::shared(parts.first()?))?;
        Some((vec![lent], copied))
    }

    fn read(&self) -> Option<(Vec<Type>, Type)> {
        let Type::Ref(_, collection) = self.lender else {
            return None;
        };
        let (collection, parts) = Self::with_generic_arguments(collection)?;
        let result = Self::holding(self.result, self.part_read(&parts)?)?;
        Some((vec![Type::shared(collection)], result))
    }

    fn part_read(&self, parts: &[Type]) -> Option<Type> {
        match *self.template {
            SyntheticTemplate::KEYS => parts.first().map(Self::shared),
            SyntheticTemplate::ITERATE_COPIED => parts.first().cloned(),
            SyntheticTemplate::ITERATE => self.item(parts),
            SyntheticTemplate::LOOK_UP
            | SyntheticTemplate::SLICE_LOOK_UP
            | SyntheticTemplate::VALUES => parts.last().map(Self::shared),
            _ => None,
        }
    }

    fn item(&self, parts: &[Type]) -> Option<Type> {
        let Type::Named(_, items) = self.result else {
            return None;
        };
        match (items.first()?, parts) {
            (Type::Ref(..), [part]) => Some(Self::shared(part)),
            (Type::Named(entry, sides), [_, _]) if sides.len() == parts.len() => Some(Type::Named(
                *entry,
                parts.iter().map(Self::shared).collect(),
            )),
            _ => None,
        }
    }

    fn with_generic_arguments(ty: &Type) -> Option<(Type, Vec<Type>)> {
        let Type::Named(binding, arguments) = ty else {
            return None;
        };
        let generics: Vec<Type> = (0..arguments.len())
            .map(|index| Type::Generic(GenericId::new(index)))
            .collect();
        Some((Type::Named(*binding, generics.clone()), generics))
    }

    fn holding(container: &Type, held: Type) -> Option<Type> {
        match container {
            Type::Named(binding, _) => Some(Type::Named(*binding, vec![held])),
            _ => None,
        }
    }

    fn shared(ty: &Type) -> Type {
        Type::shared(ty.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::CompilerSignature;
    use crate::core::BindingId;
    use crate::types::{ClosureKind, GenericId, SyntheticTemplate, Type};

    struct SignatureFixture;

    impl SignatureFixture {
        const COLLECTION: BindingId = BindingId::from_index(0);
        const RESULT: BindingId = BindingId::from_index(1);
        const PAIR: BindingId = BindingId::from_index(2);

        fn text() -> Type {
            Type::str_ref()
        }

        fn part(index: usize) -> Type {
            Type::Generic(GenericId::new(index))
        }

        fn collection(parts: &[Type]) -> Type {
            Type::Named(Self::COLLECTION, parts.to_vec())
        }

        fn result(held: Type) -> Type {
            Type::Named(Self::RESULT, vec![held])
        }

        fn function(parameters: Vec<Type>, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, parameters, Box::new(result))
        }

        fn declared(template: &'static SyntheticTemplate, held: Type) -> Option<Type> {
            let map = Self::collection(&[Self::text(), Self::text()]);
            let function = Self::function(vec![Type::shared(map)], Self::result(held));
            CompilerSignature::of(template, &function)
        }

        fn reading(held: Type) -> Option<Type> {
            let map = Self::collection(&[Self::part(0), Self::part(1)]);
            Some(Self::function(vec![Type::shared(map)], Self::result(held)))
        }
    }

    #[test]
    fn a_read_of_a_map_names_the_part_that_it_returns() {
        let key = || SignatureFixture::part(0);
        let value = || SignatureFixture::part(1);
        let lent = Type::shared(SignatureFixture::text());
        for (template, part) in [
            (&SyntheticTemplate::KEYS, key()),
            (&SyntheticTemplate::VALUES, value()),
            (&SyntheticTemplate::LOOK_UP, value()),
            (&SyntheticTemplate::SLICE_LOOK_UP, value()),
        ] {
            assert_eq!(
                SignatureFixture::declared(template, lent.clone()),
                SignatureFixture::reading(Type::shared(part)),
                "{}",
                template.text()
            );
        }
        let entry = |key, value| {
            let sides = vec![Type::shared(key), Type::shared(value)];
            Type::Named(SignatureFixture::PAIR, sides)
        };
        let lent_entry = entry(SignatureFixture::text(), SignatureFixture::text());
        assert_eq!(
            SignatureFixture::declared(&SyntheticTemplate::ITERATE, lent_entry),
            SignatureFixture::reading(entry(key(), value()))
        );
    }

    #[test]
    fn an_iteration_of_one_part_lends_or_copies_the_item() {
        let vector = Type::shared(SignatureFixture::collection(&[SignatureFixture::text()]));
        let part = SignatureFixture::part(0);
        let declared = |template, held| {
            let result = SignatureFixture::result(held);
            let function = SignatureFixture::function(vec![vector.clone()], result);
            CompilerSignature::of(template, &function)
        };
        let reading = |held| {
            let vector = SignatureFixture::collection(std::slice::from_ref(&part));
            let result = SignatureFixture::result(held);
            Some(SignatureFixture::function(
                vec![Type::shared(vector)],
                result,
            ))
        };
        let lent = Type::shared(SignatureFixture::text());
        assert_eq!(
            declared(&SyntheticTemplate::ITERATE, lent),
            reading(Type::shared(part.clone()))
        );
        assert_eq!(
            declared(&SyntheticTemplate::ITERATE_COPIED, SignatureFixture::text()),
            reading(part.clone())
        );
    }

    #[test]
    fn an_item_copied_out_of_an_option_leaves_its_borrow() {
        let option = SignatureFixture::result;
        let function = SignatureFixture::function(
            vec![option(Type::shared(SignatureFixture::text()))],
            option(SignatureFixture::text()),
        );
        let part = || SignatureFixture::part(0);
        assert_eq!(
            CompilerSignature::of(&SyntheticTemplate::COPY_OUT_OF_OPTION, &function),
            Some(SignatureFixture::function(
                vec![option(Type::shared(part()))],
                option(part())
            ))
        );
    }

    #[test]
    fn an_updated_map_keeps_each_part_and_the_key_it_is_given() {
        let text = SignatureFixture::text;
        let map = SignatureFixture::collection(&[text(), text()]);
        let function = SignatureFixture::function(vec![map.clone(), text()], map);
        let updated =
            SignatureFixture::collection(&[SignatureFixture::part(0), SignatureFixture::part(1)]);
        assert_eq!(
            CompilerSignature::of(&SyntheticTemplate::MAP_UPDATE, &function),
            Some(SignatureFixture::function(
                vec![updated.clone(), SignatureFixture::part(0)],
                updated
            ))
        );
    }

    #[test]
    fn a_template_that_returns_no_part_has_no_signature() {
        assert_eq!(
            SignatureFixture::declared(&SyntheticTemplate::PUSH, SignatureFixture::text()),
            None
        );
    }
}
