use super::generic_instance::GenericInstance;
use super::stating_rules::StatingRules;
use super::type_holes::TypeHoles;
use super::type_opening::TypeOpening;
use super::written_numbers::WrittenNumbers;
use crate::core::{BindingId, RustTemplate, TypeExprKind};
use crate::types::ty::Type;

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
        holes: &mut TypeHoles<'_>,
    ) -> Type {
        let definition = self.rules.definition(binding);
        match definition.filter(|definition| !definition.scheme.params.is_empty()) {
            Some(definition) => {
                let traits = self.rules.program().declarations.traits().table();
                GenericInstance::new(&definition.scheme, traits).open(ty, holes)
            }
            None => TypeOpening::known(ty, holes),
        }
    }

    pub(super) fn of_template(
        (template, ty): (&RustTemplate, &Type),
        holes: &mut TypeHoles<'_>,
    ) -> Type {
        match template.type_expr.kind() {
            TypeExprKind::Hole | TypeExprKind::Where(..) => {
                let written = WrittenNumbers::of(&template.type_expr);
                TypeOpening::of_numbers_except(written).open(ty, holes)
            }
            _ => TypeOpening::known(ty, holes),
        }
    }
}
