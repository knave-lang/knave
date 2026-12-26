use crate::core::RustTemplate;
use crate::types::{GenericId, SyntheticTemplate, Type};

pub(in crate::ownership) struct InlineSignature;

impl InlineSignature {
    pub(in crate::ownership) fn of(template: &RustTemplate, instantiated: &Type) -> Option<Type> {
        if SyntheticTemplate::that_wrote(template) != Some(&SyntheticTemplate::PUSH) {
            return None;
        }
        let item = instantiated.parameters()?.last()?;
        Some(instantiated.map_parts(|part| Self::generic_over(item, part)))
    }

    fn generic_over(item: &Type, ty: &Type) -> Type {
        if ty == item {
            Type::Generic(GenericId::new(0))
        } else {
            ty.map_parts(|part| Self::generic_over(item, part))
        }
    }
}
