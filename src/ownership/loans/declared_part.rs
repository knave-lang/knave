use crate::core::BindingId;
use crate::types::{GenericParam, Type};

#[derive(Clone, Copy)]
pub struct DeclaredPart<'p> {
    owner: BindingId,
    ty: &'p Type,
}

impl<'p> DeclaredPart<'p> {
    pub fn new(owner: BindingId, ty: &'p Type) -> Self {
        Self { owner, ty }
    }

    pub fn owner(&self) -> BindingId {
        self.owner
    }

    pub fn ty(&self) -> &'p Type {
        self.ty
    }

    pub fn type_within(&self, owner: &Type, parameters: &[GenericParam]) -> Type {
        match owner {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.type_within(inner, parameters),
            Type::Named(_, arguments) => {
                let replacements = parameters
                    .iter()
                    .map(|parameter| parameter.id)
                    .zip(arguments.iter().cloned())
                    .collect();
                self.ty.substitute(&replacements)
            }
            _ => self.ty.clone(),
        }
    }
}
