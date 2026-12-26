mod type_position;

pub use self::type_position::TypePosition;
use super::rust_types::RustTypeTable;
use super::ty::Type;

#[derive(Clone, Copy)]
pub struct Pipelines<'a> {
    rust_types: &'a RustTypeTable,
}

impl<'a> Pipelines<'a> {
    pub fn new(rust_types: &'a RustTypeTable) -> Self {
        Self { rust_types }
    }

    pub fn is_pipeline(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.rust_types.is_iterator(*binding))
    }

    pub fn may_hold_a_closure(&self, ty: &Type) -> bool {
        match ty {
            Type::Function(..) => true,
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.may_hold_a_closure(inner),
            Type::Named(_, arguments) => {
                self.is_pipeline(ty)
                    || arguments
                        .iter()
                        .any(|argument| self.may_hold_a_closure(argument))
            }
            Type::Var(_) | Type::Generic(_) | Type::Primitive(_) | Type::TraitObject(_) => false,
        }
    }

    pub fn has_an_impl_parameter(&self, parameters: &[Type]) -> bool {
        parameters
            .iter()
            .any(|parameter| self.emits_an_impl_parameter(parameter))
    }

    fn emits_an_impl_parameter(&self, parameter: &Type) -> bool {
        match parameter {
            Type::Function(..) => true,
            Type::Named(binding, _) => self.rust_types.is_opaque(*binding),
            _ => false,
        }
    }

    pub fn holds_an_iterator(&self, ty: &Type) -> bool {
        match ty {
            Type::Named(binding, arguments) => {
                self.rust_types.is_iterator(*binding)
                    || arguments
                        .iter()
                        .any(|argument| self.holds_an_iterator(argument))
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.holds_an_iterator(inner),
            Type::Function(..)
            | Type::Var(_)
            | Type::Generic(_)
            | Type::Primitive(_)
            | Type::TraitObject(_) => false,
        }
    }
}
