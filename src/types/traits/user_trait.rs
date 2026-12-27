use std::rc::Rc;

use crate::core::{BindingId, ModuleId, TraitAssociatedType, TraitMethod, TypeBound};

#[derive(Clone, Copy)]
pub(in crate::types) struct UserTrait<'a> {
    pub(in crate::types) module: ModuleId,
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) rust_name: &'a Rc<str>,
    pub(in crate::types) self_variable: BindingId,
    pub(in crate::types) supertraits: &'a [TypeBound],
    pub(in crate::types) associated: &'a [TraitAssociatedType],
    pub(in crate::types) methods: &'a [TraitMethod],
}

impl UserTrait<'_> {
    pub(in crate::types) fn takes_argument(&self) -> bool {
        !self.associated.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::UserTrait;
    use crate::core::{BindingId, ModuleId};

    #[test]
    fn a_trait_without_an_associated_type_takes_no_argument() {
        let rust_name: Rc<str> = "Drawn".into();
        let declaration = UserTrait {
            module: ModuleId::new(0),
            binding: BindingId::from_index(0),
            rust_name: &rust_name,
            self_variable: BindingId::from_index(1),
            supertraits: &[],
            associated: &[],
            methods: &[],
        };
        assert!(!declaration.takes_argument());
    }
}
