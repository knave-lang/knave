use std::rc::Rc;

use super::typed_associated_type::TypedAssociatedType;
use super::typed_trait_method::TypedTraitMethod;
use crate::core::{BindingId, ModuleId};
use crate::types::traits::TraitMethodInfo;
use crate::types::ty::Bound;

pub struct TypedTrait {
    pub binding: BindingId,
    pub module: ModuleId,
    pub rust_name: Rc<str>,
    pub supertraits: Vec<Bound>,
    pub associated: Vec<TypedAssociatedType>,
    pub methods: Vec<TypedTraitMethod>,
}

impl TypedTrait {
    pub(in crate::types) fn method_info(&self, method: &TypedTraitMethod) -> TraitMethodInfo {
        TraitMethodInfo {
            trait_binding: self.binding,
            rust_name: self.rust_name.clone(),
            receiver: method.receiver,
            self_place: method.self_place.clone(),
        }
    }
}
