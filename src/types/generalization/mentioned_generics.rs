use crate::types::ty::{Bound, GenericId, Type};

#[derive(Default)]
pub struct MentionedGenerics {
    ids: Vec<GenericId>,
}

impl MentionedGenerics {
    pub fn of(value: &Type) -> Self {
        let mut mentioned = Self::default();
        mentioned.collect(value);
        mentioned
    }

    pub fn exist(&self) -> bool {
        !self.ids.is_empty()
    }

    pub(in crate::types) fn collect(&mut self, value: &Type) {
        match value {
            Type::Generic(id) if !self.ids.contains(id) => self.ids.push(*id),
            Type::Generic(_) => {}
            _ => value
                .parts()
                .into_iter()
                .for_each(|part| self.collect(part)),
        }
    }

    pub fn reach<'b, Bounds: IntoIterator<Item = &'b Bound>>(
        &mut self,
        id: GenericId,
        bounds_of: &impl Fn(GenericId) -> Bounds,
    ) {
        if self.ids.contains(&id) {
            return;
        }
        self.ids.push(id);
        for argument in (bounds_of(id).into_iter()).filter_map(|bound| bound.argument.as_ref()) {
            for mentioned in Self::of(argument).ids {
                self.reach(mentioned, bounds_of);
            }
        }
    }

    pub(in crate::types) fn get(&self, position: usize) -> Option<GenericId> {
        self.ids.get(position).copied()
    }

    pub fn ids(&self) -> &[GenericId] {
        &self.ids
    }

    pub fn into_ids(self) -> Vec<GenericId> {
        self.ids
    }
}

#[cfg(test)]
mod tests {
    use super::MentionedGenerics;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::types::{Bound, GenericId, GenericParam, Type};

    struct Generics;

    impl Generics {
        fn generic(index: usize) -> Type {
            Type::Generic(GenericId::new(index))
        }

        fn function(parameters: Vec<Type>, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, parameters, Box::new(result))
        }

        fn bounded(index: usize, argument: Type) -> GenericParam {
            GenericParam {
                id: GenericId::new(index),
                name: "a".into(),
                bounds: vec![Bound::with_argument(BindingId::from_index(0), argument)],
            }
        }
    }

    #[test]
    fn collects_each_generic_once_in_order_of_mention() {
        let function = Generics::function(
            vec![Generics::generic(1), Type::Primitive(PrimitiveType::I64)],
            Generics::function(vec![Generics::generic(0)], Generics::generic(1)),
        );
        let ids = MentionedGenerics::of(&function).into_ids();
        assert_eq!(ids, vec![GenericId::new(1), GenericId::new(0)]);
    }

    #[test]
    fn a_generic_under_a_reference_is_mentioned() {
        let borrowed = Type::shared(Generics::generic(0));
        assert!(MentionedGenerics::of(&borrowed).exist());
    }

    #[test]
    fn a_concrete_type_mentions_no_generic() {
        assert!(!MentionedGenerics::of(&Type::str_ref()).exist());
    }

    #[test]
    fn reads_a_generic_by_its_position() {
        let mentioned = MentionedGenerics::of(&Generics::generic(2));
        assert_eq!(mentioned.get(0), Some(GenericId::new(2)));
        assert_eq!(mentioned.get(1), None);
    }

    #[test]
    fn follows_the_arguments_of_each_bound() {
        let owner = Generics::bounded(0, Generics::generic(1));
        let mut mentioned = MentionedGenerics::default();
        mentioned.reach(owner.id, &|id| {
            (id == owner.id)
                .then_some(&owner.bounds)
                .into_iter()
                .flatten()
        });
        assert_eq!(
            mentioned.into_ids(),
            vec![GenericId::new(0), GenericId::new(1)]
        );
    }
}
