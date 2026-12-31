use crate::types::closures::ClosureAnnotations;
use crate::types::instantiation::TypeShape;
use crate::types::ty::Type;
use crate::types::typed::{TypedLambda, TypedProgram};

#[derive(Clone, Copy)]
pub(in crate::types::instantiation) struct LambdaParameters<'p> {
    program: &'p TypedProgram,
}

impl<'p> LambdaParameters<'p> {
    pub(in crate::types::instantiation) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(in crate::types::instantiation) fn emitted(&self, lambda: &TypedLambda) -> Vec<Type> {
        let written = ClosureAnnotations::new(self.program).written_parameter_types(lambda);
        (lambda.params.iter().zip(written))
            .map(|(param, written)| {
                written.map_or_else(
                    || TypeShape::of(&param.ty).without_references(),
                    Type::clone,
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::LambdaParameters;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::ty::Type;
    use crate::types::typed::TypedExprKind;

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
