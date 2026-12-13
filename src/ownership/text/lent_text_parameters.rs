use rustc_hash::FxHashSet;

use crate::core::{BindingId, PrimitiveType};
use crate::types::{Type, TypedExprKind, TypedProgram};

pub struct LentTextParameters;

impl LentTextParameters {
    pub fn of(program: &TypedProgram) -> FxHashSet<BindingId> {
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda),
                _ => None,
            })
            .flat_map(|lambda| &lambda.params)
            .filter(|parameter| Self::view_of(&parameter.ty).is_some())
            .map(|parameter| parameter.binding)
            .collect()
    }

    pub fn view_of(lent: &Type) -> Option<Type> {
        let Type::Ref(lifetime, inner) = lent else {
            return None;
        };
        (**inner == Type::Primitive(PrimitiveType::String))
            .then(|| Type::Ref(*lifetime, Box::new(Type::Primitive(PrimitiveType::Str))))
    }
}
