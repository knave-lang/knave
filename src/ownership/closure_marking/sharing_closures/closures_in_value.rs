use crate::core::BindingId;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::{TypedExpr, TypedExprKind};

pub struct ClosuresInValue<'e> {
    sources: Vec<&'e TypedExpr>,
}

impl<'e> ClosuresInValue<'e> {
    pub fn of(value: &'e TypedExpr) -> Self {
        Self {
            sources: Self::sources_of(value),
        }
    }

    pub fn written(&self) -> impl Iterator<Item = LambdaAddress> + '_ {
        (self.sources.iter()).filter_map(|source| match &source.kind {
            TypedExprKind::Fn(closure) => Some(LambdaAddress::of(closure)),
            _ => None,
        })
    }

    pub fn holding_locals(&self) -> impl Iterator<Item = BindingId> + '_ {
        (self.sources.iter()).filter_map(|source| source.place_root())
    }

    fn sources_of(value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        if !value.ty.holds_function() {
            return Vec::new();
        }
        let is_a_source =
            matches!(value.kind, TypedExprKind::Fn(_)) || value.place_root().is_some();
        match &value.kind {
            _ if is_a_source => vec![value],
            TypedExprKind::Control(control) => Self::sources_among(control.results()),
            _ => Self::sources_among(value.children()),
        }
    }

    fn sources_among(values: Vec<&'e TypedExpr>) -> Vec<&'e TypedExpr> {
        (values.into_iter()).flat_map(Self::sources_of).collect()
    }
}
