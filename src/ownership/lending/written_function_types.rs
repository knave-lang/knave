use rustc_hash::FxHashMap;

use super::parameter_place::ParameterPlace;
use crate::core::{BindingId, ReferenceKind};
use crate::types::{Type, TypedExprKind, TypedProgram};

pub struct WrittenFunctionTypes<'p> {
    types: FxHashMap<BindingId, &'p Type>,
}

impl<'p> WrittenFunctionTypes<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        let types = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(&lambda.params),
                _ => None,
            })
            .flatten()
            .filter(|parameter| parameter.has_annotation)
            .map(|parameter| (parameter.binding, &parameter.ty))
            .collect();
        Self { types }
    }

    pub fn allow(&self, taker: ParameterPlace, borrow: ReferenceKind) -> bool {
        (self.types.get(&taker.function)).is_none_or(|written| {
            let taken = (written.parameters()).and_then(|taken| taken.get(taker.position));
            matches!(
                (taken, borrow),
                (Some(Type::Ref(..)), ReferenceKind::Shared)
                    | (Some(Type::Mut(..)), ReferenceKind::Mutable)
            )
        })
    }
}
