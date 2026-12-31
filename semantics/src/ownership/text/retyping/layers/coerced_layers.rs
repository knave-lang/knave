use crate::types::{Type, TypedControl, TypedExpr};

pub struct CoercedLayers(usize);

impl CoercedLayers {
    pub fn of_control(control: &TypedControl, ty: &Type) -> Self {
        Self::between((control.results().first()).map(|result| &result.ty), ty)
    }

    pub fn of_call(callee: &TypedExpr, ty: &Type) -> Self {
        Self::between(callee.ty.function_result(), ty)
    }

    pub fn between(held: Option<&Type>, ty: &Type) -> Self {
        let held = held.map_or(0, Type::reference_depth);
        Self(held.saturating_sub(ty.reference_depth()))
    }

    pub fn off(&self, held: &Type) -> Type {
        (0..self.0).fold(held.clone(), |ty, _| match ty {
            Type::Ref(_, inner) if inner.is_reference() => *inner,
            other => other,
        })
    }
}
