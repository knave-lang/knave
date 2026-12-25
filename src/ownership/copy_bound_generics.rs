use rustc_hash::FxHashSet;

use super::subtree::Subtree;
use crate::types::{
    CopyRules, GenericId, InferredCopies, InstantiationReport, Type, TypedDefinition, TypedProgram,
};

pub struct CopyBoundGenerics<'p> {
    program: &'p TypedProgram,
    instantiations: &'p InstantiationReport,
    copy: CopyRules<'p>,
}

impl<'p> CopyBoundGenerics<'p> {
    pub fn new(program: &'p TypedProgram, instantiations: &'p InstantiationReport) -> Self {
        Self {
            program,
            instantiations,
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub fn under(&self, inferred: &InferredCopies) -> FxHashSet<GenericId> {
        let mut bound = FxHashSet::default();
        if inferred.is_empty() {
            return bound;
        }
        let mut found = self.of_parameters(inferred);
        while let Some(generic) = found.pop() {
            if bound.insert(generic) {
                found.extend(self.passed_to(generic));
            }
        }
        bound
    }

    fn of_parameters(&self, inferred: &InferredCopies) -> Vec<GenericId> {
        (self.definitions())
            .flat_map(|definition| Subtree::of(&definition.value))
            .flat_map(|expr| expr.binders())
            .filter(|binder| inferred.copied_again_at(binder.binding).is_some())
            .flat_map(|binder| Self::generics_in(&binder.ty))
            .collect()
    }

    fn passed_to(&self, generic: GenericId) -> Vec<GenericId> {
        (self.definitions())
            .flat_map(|definition| {
                (self.instantiations).passed_types_of(definition.binding, generic)
            })
            .filter_map(|(_, passed)| passed)
            .filter(|passed| self.is_copy_with_copy_parts(passed))
            .flat_map(|passed| Self::generics_in(&passed))
            .collect()
    }

    fn definitions(&self) -> impl Iterator<Item = &'p TypedDefinition> {
        (self.program.modules.iter()).flat_map(|module| &module.definitions)
    }

    fn is_copy_with_copy_parts(&self, passed: &Type) -> bool {
        (self.copy.path_rules()).hold_when(passed, |part| {
            matches!(part, Type::Generic(_)).then_some(true)
        })
    }

    fn generics_in(ty: &Type) -> Vec<GenericId> {
        match ty {
            Type::Generic(generic) => vec![*generic],
            _ => (ty.parts().into_iter())
                .flat_map(Self::generics_in)
                .collect(),
        }
    }
}
