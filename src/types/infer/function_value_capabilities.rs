use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::checker::TypeChecker;
use crate::types::forms::{
    BoxedTypes, FunctionValueWrappers, LiteralDefaultNotes, ReferenceLayers, ReportedErrors,
};
use crate::types::passing::{CalleePassing, ParameterSlot};
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;
use crate::types::wrapper::PreparedFunctionValue;

impl BoxedTypes for TypeChecker {
    fn is_box(&self, ty: &Type) -> bool {
        self.declarations.types().is_box(ty)
    }

    fn boxed_object(&self, ty: &Type) -> Option<BindingId> {
        self.declarations.types().boxed_object(ty)
    }
}

impl ReferenceLayers for TypeChecker {
    fn referent(&self, ty: &Type) -> Type {
        let (referent, _) = self.reference_peeling().peel(ty);
        referent
    }
}

impl ReportedErrors for TypeChecker {
    fn follows_reported_error(&self, function: BindingId) -> bool {
        self.schemes.outcomes.follows_reported_error(function)
    }
}

impl LiteralDefaultNotes for TypeChecker {
    fn note_literal_default(&mut self, slot: ParameterSlot, diagnostic: Diagnostic) -> Diagnostic {
        CalleePassing::new(self).explain_literal_default(slot, diagnostic)
    }
}

impl FunctionValueWrappers for TypeChecker {
    fn prepare_wrapper(
        &mut self,
        expected_parameters: &[Type],
        value: TypedExpr,
        function: BindingId,
    ) -> PreparedFunctionValue {
        self.function_value_wrapper()
            .prepare(expected_parameters, value, function)
    }
}

#[cfg(test)]
mod tests {
    use crate::types::Type;
    use crate::types::collected_program_fixture::CollectedProgramFixture;
    use crate::types::forms::BoxedTypes;

    #[test]
    fn only_the_box_of_the_prelude_is_a_box() {
        let fixture = CollectedProgramFixture::new("(defn main ())");
        let checker = fixture.checker();
        let rust_types = checker.declarations.types().rust_types();
        let box_binding = rust_types
            .box_binding()
            .expect("the prelude declares a box");
        assert!(checker.is_box(&Type::Named(box_binding, vec![Type::bool()])));
        assert!(!checker.is_box(&Type::bool()));
    }
}
