use super::written_extent::WrittenExtent;
use crate::types::ty::Type;

pub(in crate::types) struct WrittenParts {
    declared: Option<Vec<WrittenExtent>>,
}

impl WrittenParts {
    pub(in crate::types) fn all_whole() -> Self {
        Self { declared: None }
    }

    pub(in crate::types) fn of_declared(declared: &[&Type], arguments: WrittenExtent) -> Self {
        let holds_a_hole = declared.iter().any(|declared| declared.has_vars());
        if arguments == WrittenExtent::Whole && !holds_a_hole {
            return Self::all_whole();
        }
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
    use crate::types::ty::{GenericId, Type, TypeVar};
    use crate::types::written_parameters::WrittenExtent;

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
    fn a_written_argument_writes_no_hole_of_the_declaration() {
        let hole = Type::Var(TypeVar::new(0));
        let extent = PartsFixture::extent(hole, WrittenExtent::Whole);
        assert_eq!(extent, WrittenExtent::Nowhere);
    }
}
