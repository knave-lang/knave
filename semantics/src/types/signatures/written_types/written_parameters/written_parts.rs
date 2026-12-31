use super::written_extent::WrittenExtent;
use crate::types::ty::Type;

pub(in crate::types) struct WrittenParts {
    declared: Option<Vec<WrittenExtent>>,
}

impl WrittenParts {
    pub(in crate::types) fn with_fresh_arguments(declared: &[&Type]) -> Self {
        Self::hiding_no_argument(declared)
    }

    pub(in crate::types) fn of_declared(declared: &[&Type], arguments: WrittenExtent) -> Self {
        match arguments {
            WrittenExtent::Whole => Self::hiding_no_argument(declared),
            WrittenExtent::Nowhere | WrittenExtent::Outermost => Self::of_each(declared),
        }
    }

    fn hiding_no_argument(declared: &[&Type]) -> Self {
        if declared.iter().any(|declared| declared.has_vars()) {
            Self::of_each(declared)
        } else {
            Self { declared: None }
        }
    }

    fn of_each(declared: &[&Type]) -> Self {
        let extents = declared.iter().copied().map(WrittenExtent::of_declared);
        Self {
            declared: Some(extents.collect()),
        }
    }

    pub(in crate::types) fn at(&self, position: usize) -> WrittenExtent {
        match &self.declared {
            Some(extents) => extents[position],
            None => WrittenExtent::Whole,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenParts;
    use crate::types::ClosureKind;
    use crate::types::signatures::written_types::written_parameters::written_extent::WrittenExtent;
    use crate::types::ty::{GenericId, Type, TypeVar};

    struct PartsFixture;

    impl PartsFixture {
        fn extent(declared: Type, arguments: WrittenExtent) -> WrittenExtent {
            WrittenParts::of_declared(&[&declared], arguments).at(0)
        }
    }

    #[test]
    fn a_written_argument_writes_the_type_parameter_it_fills() {
        let generic = Type::Generic(GenericId::new(0));
        let extent = PartsFixture::extent(generic, WrittenExtent::Whole);
        assert_eq!(extent, WrittenExtent::Whole);
    }

    #[test]
    fn an_unwritten_argument_leaves_the_type_parameter_unwritten() {
        let generic = Type::Generic(GenericId::new(0));
        let extent = PartsFixture::extent(generic, WrittenExtent::Nowhere);
        assert_eq!(extent, WrittenExtent::Nowhere);
    }

    #[test]
    fn a_fresh_argument_leaves_the_declaration_around_it_written() {
        let function = Type::Function(
            ClosureKind::Fn,
            vec![Type::Generic(GenericId::new(0))],
            Box::new(Type::bool()),
        );
        let extent = WrittenParts::with_fresh_arguments(&[&function]).at(0);
        assert_eq!(extent, WrittenExtent::Whole);
    }

    #[test]
    fn a_fresh_argument_writes_no_hole_of_the_declaration() {
        let hole = Type::Var(TypeVar::new(0));
        let extent = WrittenParts::with_fresh_arguments(&[&hole]).at(0);
        assert_eq!(extent, WrittenExtent::Nowhere);
    }

    #[test]
    fn a_written_argument_writes_no_hole_of_the_declaration() {
        let hole = Type::Var(TypeVar::new(0));
        let extent = PartsFixture::extent(hole, WrittenExtent::Whole);
        assert_eq!(extent, WrittenExtent::Nowhere);
    }
}
