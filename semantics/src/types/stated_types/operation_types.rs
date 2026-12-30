use rustc_hash::FxHashMap;

use super::stating_rules::StatingRules;
use super::type_holes::TypeHoles;
use super::type_opening::TypeOpening;
use super::written_numbers::WrittenNumbers;
use crate::core::{BindingId, RustTemplate, TypeExprKind};
use crate::types::ty::{GenericId, Scheme, Type};

pub(super) struct OperationTypes<'r, R> {
    rules: &'r R,
}

impl<'r, R: StatingRules> OperationTypes<'r, R> {
    pub(super) fn new(rules: &'r R) -> Self {
        Self { rules }
    }

    pub(super) fn of_definition(
        &self,
        (binding, ty): (BindingId, &Type),
        holes: &mut TypeHoles,
    ) -> Type {
        match self.rules.definition(binding) {
            Some(definition) if !definition.scheme.params.is_empty() => {
                Self::instance_of(&definition.scheme, holes)
            }
            _ => ty.clone(),
        }
    }

    fn instance_of(scheme: &Scheme, holes: &mut TypeHoles) -> Type {
        let opened: FxHashMap<GenericId, Type> = (scheme.params.iter())
            .map(|param| (param.id, holes.hole()))
            .collect();
        scheme.body.substitute(&opened)
    }

    pub(super) fn of_template(
        (template, ty): (&RustTemplate, &Type),
        holes: &mut TypeHoles,
    ) -> Type {
        match template.type_expr.kind() {
            TypeExprKind::Hole | TypeExprKind::Where(..) => {
                let written = WrittenNumbers::of(&template.type_expr);
                TypeOpening::of_numbers_except(written).open(ty, holes)
            }
            _ => ty.clone(),
        }
    }
}
