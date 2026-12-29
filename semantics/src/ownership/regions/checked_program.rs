use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::OwnershipChecker;
use crate::typed_fixtures::TypedSource;
use crate::types::{InstantiationReport, TypedExprKind, TypedLambda, TypedProgram};

pub struct CheckedProgram {
    program: TypedProgram,
}

impl CheckedProgram {
    pub fn of(source: &str) -> Self {
        let mut program = TypedSource::expand(source).typed();
        let verdict = OwnershipChecker::check(&mut program, &InstantiationReport::default());
        assert!(!verdict.is_refused(), "the fixture checks");
        Self { program }
    }

    pub fn program(&self) -> &TypedProgram {
        &self.program
    }

    pub fn lambda(&self, function: &str) -> &TypedLambda {
        self.program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter(|definition| self.name(definition.binding) == function)
            .find_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.as_ref()),
                _ => None,
            })
            .expect("the function is defined")
    }

    pub fn binding(&self, function: &str) -> BindingId {
        self.program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .map(|definition| definition.binding)
            .find(|binding| self.name(*binding) == function)
            .expect("the function is defined")
    }

    pub fn parameter_names(
        &self,
        lambda: &TypedLambda,
        bindings: &FxHashSet<BindingId>,
    ) -> Vec<&str> {
        lambda
            .params
            .iter()
            .filter(|param| bindings.contains(&param.binding))
            .map(|param| self.name(param.binding))
            .collect()
    }

    fn name(&self, binding: BindingId) -> &str {
        self.program.bindings.get(binding).name()
    }
}
