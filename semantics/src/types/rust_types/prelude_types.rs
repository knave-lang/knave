use super::pipelines::Pipelines;
use super::rust_types::{RustType, RustTypeTable};
use crate::types::ty::Type;

pub(in crate::types) struct PreludeTypes<'t> {
    rust_types: &'t RustTypeTable,
}

impl<'t> PreludeTypes<'t> {
    pub(in crate::types) fn new(rust_types: &'t RustTypeTable) -> Self {
        Self { rust_types }
    }

    pub(in crate::types) fn iterator_item<'i>(&self, ty: &'i Type) -> Option<&'i Type> {
        let names_the_iterator = matches!(
            ty,
            Type::Named(binding, _) if self.rust_types.iterator_binding() == Some(*binding)
        );
        names_the_iterator
            .then(|| Pipelines::new(self.rust_types).yielded_item(ty))
            .flatten()
    }

    pub(in crate::types) fn slice_of(&self, element: Type) -> Type {
        let slice = self
            .rust_types
            .binding_with_template(RustType::SLICE_TEMPLATE)
            .expect("the prelude defines a slice type");
        Type::Named(slice, vec![element])
    }

    pub(in crate::types) fn option_type(&self, value: Type) -> Type {
        let option = self
            .rust_types
            .option_binding()
            .expect("the prelude defines an option type");
        Type::Named(option, vec![Type::shared(value)])
    }

    pub(in crate::types) fn iterator_type(&self, item: Type) -> Type {
        let iterator = self
            .rust_types
            .iterator_binding()
            .expect("the prelude defines an iterator type");
        Type::Named(iterator, vec![item])
    }

    pub(in crate::types) fn pair_of(&self, first: Type, second: Type) -> Type {
        let pair = self
            .rust_types
            .pair_binding()
            .expect("the prelude defines a pair type");
        Type::Named(pair, vec![first, second])
    }

    pub(in crate::types) fn nested_vector_of(&self, depth: usize, element: &Type) -> Type {
        let vector = self
            .rust_types
            .binding_with_template(RustType::VECTOR_TEMPLATE)
            .expect("the prelude defines a vector type");
        (0..depth).fold(element.clone(), |ty, _| Type::Named(vector, vec![ty]))
    }
}
