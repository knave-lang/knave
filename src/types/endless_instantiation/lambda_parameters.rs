use super::TypeShape;
use crate::types::closure_annotations::ClosureAnnotations;
use crate::types::ty::Type;
use crate::types::typed::{TypedLambda, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct LambdaParameters<'p> {
    program: &'p TypedProgram,
}

impl<'p> LambdaParameters<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn emitted(&self, lambda: &TypedLambda) -> Vec<Type> {
        let are_left_out = ClosureAnnotations::new(self.program).are_left_out(lambda);
        let checked = lambda.params.iter().map(|param| &param.ty);
        let emitted = checked.map(|checked| {
            if are_left_out || self.holds_an_opaque_type(checked) {
                TypeShape::of(checked).without_references()
            } else {
                checked.clone()
            }
        });
        emitted.collect()
    }

    fn holds_an_opaque_type(&self, checked: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        let is_opaque =
            matches!(checked, Type::Named(binding, _) if rust_types.is_opaque(*binding));
        is_opaque
            || checked
                .parts()
                .into_iter()
                .any(|part| self.holds_an_opaque_type(part))
    }
}

#[cfg(test)]
mod tests {
    use super::LambdaParameters;
    use crate::types::ty::Type;
    use crate::types::typed::TypedExprKind;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    #[test]
    fn a_parameter_that_holds_an_opaque_type_shows_no_reference() {
        let typed = TypedProgramFixture::new(
            "(defn caller () (local f (fn (items) (count items))) (println (f (iter (vec 1)))))",
        );
        let TypedExprKind::Fn(lambda) = &typed.last_let_value("caller").kind else {
            panic!("the local holds a lambda");
        };
        let mut lambda = lambda.as_ref().clone();
        let opaque = lambda.params[0].ty.clone();
        lambda.params[0].ty = Type::shared(opaque.clone());
        let emitted = LambdaParameters::new(typed.program()).emitted(&lambda);
        assert!(!emitted[0].is_reference());
    }
}
