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
}
