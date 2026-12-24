use std::rc::Rc;

use crate::core::{BindingId, Expr, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::checker::TypeChecker;
use crate::types::forms::{StructDeclarations, UpdateBounds};
use crate::types::structs::StructDefinition;
use crate::types::ty::Type;

impl StructDeclarations for TypeChecker {
    fn instantiated_fields(&self, binding: BindingId, arguments: &[Type]) -> Vec<(Rc<str>, Type)> {
        self.declarations
            .types()
            .structs
            .get(binding)
            .map(|definition| definition.instantiated_fields(arguments))
            .unwrap_or_default()
    }

    fn is_struct(&self, binding: BindingId) -> bool {
        self.declared_types().is_struct(binding)
    }

    fn names_struct(&self, ty: &Type) -> bool {
        self.is_struct_type(ty)
    }

    fn structs_with_fields(&self, fields: &[(FieldLabel, Expr)]) -> Vec<BindingId> {
        let declares_every_field = |definition: &StructDefinition| {
            fields
                .iter()
                .all(|(label, _)| definition.field(&label.name).is_some())
        };
        (self.declarations.types().structs.iter())
            .filter(|(_, definition)| declares_every_field(definition))
            .map(|(binding, _)| binding)
            .collect()
    }
}

impl UpdateBounds for TypeChecker {
    fn unbound_update(&self, owner: &Type, span: Span) -> Diagnostic {
        let shown = self.display().show(owner);
        self.field_bounds().unbound_update(&shown, owner, span)
    }
}

#[cfg(test)]
mod tests {
    use crate::types::Type;
    use crate::types::collected_program_fixture::CollectedProgramFixture;
    use crate::types::forms::StructDeclarations;

    #[test]
    fn only_a_struct_type_names_a_struct() {
        let fixture =
            CollectedProgramFixture::new("(defstruct plotted-point :x i64) (defn main ())");
        assert!(
            fixture
                .checker
                .names_struct(&fixture.type_named("plotted-point"))
        );
        assert!(!fixture.checker.names_struct(&Type::bool()));
    }
}
