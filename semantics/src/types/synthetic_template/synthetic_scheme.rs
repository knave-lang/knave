use super::super::ty::{GenericId, GenericParam, Lifetime, Scheme, Type};
use super::{SyntheticTemplate, TemplateRead};
use crate::core::ClosureKind;

pub struct SyntheticScheme {
    parameters: Vec<Type>,
    result: Type,
}

impl SyntheticScheme {
    pub fn of(template: &SyntheticTemplate, function: &Type) -> Option<Self> {
        let Type::Function(_, parameters, result) = function else {
            return None;
        };
        let (parameters, result) = Self::lent_by(template.read(), parameters.first()?, result)?;
        Some(Self { parameters, result })
    }

    pub fn into_parts(self) -> (Vec<Type>, Type) {
        (self.parameters, self.result)
    }

    pub fn asked_with(mut self, function: &Type) -> Scheme {
        let given = function.parameters().unwrap_or_default();
        let queries = given.iter().skip(self.parameters.len()).cloned();
        self.parameters.extend(queries);
        let body = Type::Function(ClosureKind::Fn, self.parameters, Box::new(self.result));
        Scheme {
            lifetimes: Vec::new(),
            params: Self::variables(&body),
            body,
        }
    }

    fn variables(body: &Type) -> Vec<GenericParam> {
        let mut variables: Vec<GenericParam> = Vec::new();
        let mut waiting = vec![body];
        while let Some(part) = waiting.pop() {
            match part {
                Type::Generic(id) if !variables.iter().any(|known| known.id == *id) => {
                    variables.push(GenericParam {
                        id: *id,
                        name: "".into(),
                        bounds: Vec::new(),
                    });
                }
                _ => waiting.extend(part.parts()),
            }
        }
        variables
    }

    fn lent_by(read: TemplateRead, first: &Type, result: &Type) -> Option<(Vec<Type>, Type)> {
        match read {
            TemplateRead::WholeMap => Self::updating(first),
            TemplateRead::ItemOfAnOption => Self::copying_out(first),
            TemplateRead::EachItem => {
                Self::reading(first, result, |parts| Self::iterated(result, parts))
            }
            TemplateRead::EachItemCopied => {
                Self::reading(first, result, |parts| parts.first().cloned())
            }
            TemplateRead::EachKey => Self::reading(first, result, |parts| {
                parts.first().cloned().map(Self::shared)
            }),
            TemplateRead::LastArgument => Self::reading(first, result, |parts| {
                parts.last().cloned().map(Self::shared)
            }),
            TemplateRead::Nothing => None,
        }
    }

    fn reading(
        collection: &Type,
        result: &Type,
        read: impl FnOnce(&[Type]) -> Option<Type>,
    ) -> Option<(Vec<Type>, Type)> {
        let Type::Ref(_, held) = collection else {
            return None;
        };
        let (held, parts) = Self::generalized(held)?;
        let given = Self::holding(result, read(&parts)?)?;
        Some((vec![Self::shared(held)], given))
    }

    fn iterated(result: &Type, parts: &[Type]) -> Option<Type> {
        match (Self::argument(result)?, parts) {
            (Type::Ref(..), [part]) => Some(Self::shared(part.clone())),
            (Type::Named(entry, sides), [_, _]) if sides.len() == parts.len() => {
                let sides = parts.iter().cloned().map(Self::shared).collect();
                Some(Type::Named(*entry, sides))
            }
            _ => None,
        }
    }

    fn argument(ty: &Type) -> Option<&Type> {
        match ty {
            Type::Named(_, arguments) => arguments.first(),
            _ => None,
        }
    }

    fn updating(map: &Type) -> Option<(Vec<Type>, Type)> {
        let (map, parts) = Self::generalized(map)?;
        let [key, value] = parts.as_slice() else {
            return None;
        };
        let updater = Type::Function(
            ClosureKind::Fn,
            vec![value.clone()],
            Box::new(value.clone()),
        );
        let parameters = vec![map.clone(), key.clone(), updater, value.clone()];
        Some((parameters, map))
    }

    fn copying_out(option: &Type) -> Option<(Vec<Type>, Type)> {
        let (copied, parts) = Self::generalized(option)?;
        let lent = Self::shared(parts.first()?.clone());
        Some((vec![Self::holding(option, lent)?], copied))
    }

    fn generalized(ty: &Type) -> Option<(Type, Vec<Type>)> {
        let Type::Named(binding, arguments) = ty else {
            return None;
        };
        let parts: Vec<Type> = (0..arguments.len())
            .map(|index| Type::Generic(GenericId::new(index)))
            .collect();
        Some((Type::Named(*binding, parts.clone()), parts))
    }

    fn holding(option: &Type, held: Type) -> Option<Type> {
        match option {
            Type::Named(binding, _) => Some(Type::Named(*binding, vec![held])),
            _ => None,
        }
    }

    fn shared(ty: Type) -> Type {
        Type::Ref(Lifetime::Elided, Box::new(ty))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ty::{GenericId, Type};
    use super::{SyntheticScheme, SyntheticTemplate};
    use crate::core::{BindingId, ClosureKind};

    struct Lent;

    impl Lent {
        fn holding(part: Type) -> Type {
            Type::Named(BindingId::from_index(0), vec![part])
        }

        fn parts(
            template: &SyntheticTemplate,
            (collection, result): (Type, Type),
        ) -> Option<(Vec<Type>, Type)> {
            let used = Type::Function(ClosureKind::Fn, vec![collection], Box::new(result));
            SyntheticScheme::of(template, &used).map(SyntheticScheme::into_parts)
        }
    }

    #[test]
    fn an_option_copied_out_gives_the_part_that_it_lends() {
        let part = Type::Generic(GenericId::new(0));
        let lent = Lent::holding(Type::shared(Type::str_ref()));
        assert_eq!(
            Lent::parts(
                &SyntheticTemplate::COPY_OUT_OF_OPTION,
                (lent, Lent::holding(Type::str_ref()))
            ),
            Some((
                vec![Lent::holding(Type::shared(part.clone()))],
                Lent::holding(part)
            ))
        );
    }

    #[test]
    fn a_collection_iterated_by_copy_gives_its_parts() {
        let part = Type::Generic(GenericId::new(0));
        let views = Lent::holding(Type::str_ref());
        assert_eq!(
            Lent::parts(
                &SyntheticTemplate::ITERATE_COPIED,
                (Type::shared(views.clone()), views)
            ),
            Some((
                vec![Type::shared(Lent::holding(part.clone()))],
                Lent::holding(part)
            ))
        );
    }
}
