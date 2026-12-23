use super::let_values::LetValues;
use crate::core::{BindingId, RustTemplate, TypeExpr, TypeExprKind};
use crate::types::{
    PassedCall, SyntheticTemplate, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
};

#[derive(Clone, Copy)]
pub struct MapLookups<'p> {
    lets: &'p LetValues<'p>,
}

impl<'p> MapLookups<'p> {
    pub fn new(lets: &'p LetValues<'p>) -> Self {
        Self { lets }
    }

    pub fn lend_from_the_collection(callee: &TypedExpr) -> bool {
        Self::template(callee)
            .is_some_and(|template| SyntheticTemplate::named(&template.template).is_some())
    }

    pub fn take_every_borrow(&self, callee: &TypedExpr, map: &TypedArgument) -> bool {
        Self::template(callee)
            .is_some_and(|template| *template.template == *SyntheticTemplate::LOOK_UP.text())
            && self.has_literal_keys(&map.value)
    }

    fn template(callee: &TypedExpr) -> Option<&RustTemplate> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Some(template),
            _ => None,
        }
    }

    fn has_literal_keys(&self, map: &TypedExpr) -> bool {
        match &map.kind {
            TypedExprKind::Borrow(_, inner) => self.has_literal_keys(inner),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                (self.lets.value(*binding)).is_some_and(|value| self.has_literal_keys(value))
            }
            _ => PassedCall::of(map).is_some_and(|built| self.is_built_from_literal_keys(built)),
        }
    }

    fn is_built_from_literal_keys(&self, built: PassedCall<'_>) -> bool {
        let signature = Self::template(built.callee).map(|template| &template.type_expr);
        let Some(keys) = signature.and_then(Self::key_positions) else {
            return false;
        };
        keys.into_iter()
            .all(|position| Self::is_a_literal(&built.arguments[position].value))
    }

    fn key_positions(signature: &TypeExpr) -> Option<Vec<usize>> {
        match signature.kind() {
            TypeExprKind::Where(_, body) => Self::key_positions(body),
            TypeExprKind::Function(_, parameters, result) => {
                let TypeExprKind::Named(_, contents) = result.kind() else {
                    return None;
                };
                let [key, _] = contents.as_slice() else {
                    return None;
                };
                let positions = Self::positions_of(Self::variable(key)?, parameters);
                (!positions.is_empty()).then_some(positions)
            }
            _ => None,
        }
    }

    fn positions_of(variable: BindingId, parameters: &[TypeExpr]) -> Vec<usize> {
        (parameters.iter().enumerate())
            .filter(|(_, parameter)| Self::variable(parameter) == Some(variable))
            .map(|(position, _)| position)
            .collect()
    }

    fn variable(written: &TypeExpr) -> Option<BindingId> {
        match written.kind() {
            TypeExprKind::Named(binding, arguments) if arguments.is_empty() => Some(*binding),
            _ => None,
        }
    }

    fn is_a_literal(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_)))
    }
}
