use rustc_hash::FxHashMap;

use crate::types::ty::Type;

#[derive(Clone, Copy)]
pub(super) struct TypeShape<'t> {
    ty: &'t Type,
}

impl<'t> TypeShape<'t> {
    pub(super) fn of(ty: &'t Type) -> Self {
        Self { ty }
    }

    pub(super) fn size(self) -> usize {
        1 + self.parts().map(Self::size).sum::<usize>()
    }

    pub(super) fn reference_count(self) -> usize {
        let within = self.parts().map(Self::reference_count);
        usize::from(self.ty.is_reference()) + within.sum::<usize>()
    }

    pub(super) fn referent_at(self, levels: usize) -> &'t Type {
        (0..levels).fold(self.ty, |reached, _| reached.referent())
    }

    pub(super) fn constructor_counts(self) -> FxHashMap<Type, usize> {
        let mut counts = FxHashMap::default();
        self.count_constructors(&mut counts);
        counts
    }

    fn count_constructors(self, counts: &mut FxHashMap<Type, usize>) {
        *counts.entry(self.constructor()).or_default() += 1;
        for part in self.parts() {
            part.count_constructors(counts);
        }
    }

    pub(super) fn without_references(self) -> Type {
        self.rebuilt(Self::without_references)
    }

    pub(super) fn without_nested_references(self) -> Type {
        match self.ty {
            Type::Function(kind, parameters, result) => {
                let parameters = parameters.iter().map(Self::of);
                Type::Function(
                    *kind,
                    parameters.map(Self::behind_one_reference).collect(),
                    Box::new(Self::of(result).behind_one_reference()),
                )
            }
            _ => self.behind_one_reference(),
        }
    }

    fn constructor(self) -> Type {
        match self.ty {
            Type::Ref(..) => Type::shared(Type::unit()),
            Type::Mut(..) => Type::mutable(Type::unit()),
            _ => self.rebuilt(|_| Type::unit()),
        }
    }

    fn behind_one_reference(self) -> Type {
        match self.ty {
            Type::Ref(..) => Type::shared(self.without_references()),
            Type::Mut(..) => Type::mutable(self.without_references()),
            _ => self.without_references(),
        }
    }

    fn rebuilt(self, part: impl Fn(Self) -> Type) -> Type {
        let rebuild = |ty: &'t Type| part(Self::of(ty));
        match self.ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => rebuild(inner),
            Type::Named(binding, arguments) => {
                Type::Named(*binding, arguments.iter().map(rebuild).collect())
            }
            Type::Function(kind, parameters, result) => Type::Function(
                *kind,
                parameters.iter().map(rebuild).collect(),
                Box::new(rebuild(result)),
            ),
            other => other.clone(),
        }
    }

    fn parts(self) -> impl Iterator<Item = Self> {
        self.ty.parts().into_iter().map(Self::of)
    }
}

#[cfg(test)]
mod tests {
    use super::TypeShape;
    use crate::core::ClosureKind;
    use crate::types::ty::Type;

    #[test]
    fn a_type_counts_its_parts_and_its_references() {
        let unit = Type::unit();
        let nested = Type::Function(
            ClosureKind::Fn,
            vec![Type::shared(Type::mutable(unit.clone())), unit.clone()],
            Box::new(unit.clone()),
        );
        assert_eq!(TypeShape::of(&nested).size(), 6);
        assert_eq!(TypeShape::of(&nested).reference_count(), 2);
        assert_eq!(TypeShape::of(&unit).reference_count(), 0);
    }

    #[test]
    fn a_type_loses_as_many_references_as_asked() {
        let unit = Type::unit();
        let nested = Type::shared(Type::mutable(unit.clone()));
        assert_eq!(TypeShape::of(&nested).referent_at(0), &nested);
        assert_eq!(TypeShape::of(&nested).referent_at(2), &unit);
    }

    #[test]
    fn each_kind_of_reference_is_a_constructor_of_its_own() {
        let unit = Type::unit();
        let nested = Type::shared(Type::shared(Type::mutable(unit.clone())));
        let counts = TypeShape::of(&nested).constructor_counts();
        let expected = [
            (Type::shared(unit.clone()), 2),
            (Type::mutable(unit.clone()), 1),
            (unit, 1),
        ];
        assert_eq!(counts, expected.into_iter().collect());
    }

    #[test]
    fn a_function_keeps_one_reference_of_each_parameter() {
        let unit = Type::unit();
        let with_parameters =
            |parameters| Type::Function(ClosureKind::Fn, parameters, Box::new(Type::unit()));
        let nested = with_parameters(vec![
            Type::shared(Type::shared(unit.clone())),
            Type::mutable(Type::shared(unit.clone())),
        ]);
        assert_eq!(
            TypeShape::of(&nested).without_nested_references(),
            with_parameters(vec![Type::shared(unit.clone()), Type::mutable(unit)])
        );
    }
}
