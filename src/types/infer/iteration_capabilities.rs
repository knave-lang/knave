use crate::core::BindingId;
use crate::types::TypeVar;
use crate::types::checker::TypeChecker;
use crate::types::forms::{
    CopyOnlyUnknowns, CopyTypes, LiteralKinds, PairShapes, PipelineShapes, SliceTypes,
};
use crate::types::ty::Type;
use crate::types::unifier::LiteralKind;

impl PipelineShapes for TypeChecker {
    fn is_pipeline(&self, ty: &Type) -> bool {
        self.prelude_types().is_pipeline(ty)
    }
}

impl PairShapes for TypeChecker {
    fn pair_of(&self, first: Type, second: Type) -> Type {
        self.prelude_types().pair_of(first, second)
    }
}

impl CopyTypes for TypeChecker {
    fn is_copy(&self, ty: &Type) -> bool {
        self.copy_rules().is_copy(ty)
    }
}

impl CopyOnlyUnknowns for TypeChecker {
    fn allows_only_copy_values(&self, var: TypeVar) -> bool {
        self.passing_facts().allows_only_copy_values(var)
    }
}

impl LiteralKinds for TypeChecker {
    fn literal_kind(&self, var: TypeVar) -> Option<LiteralKind> {
        self.unifier.literal_kind(var)
    }
}

impl SliceTypes for TypeChecker {
    fn is_slice(&self, binding: BindingId) -> bool {
        self.declarations.types().rust_types.is_slice(binding)
    }
}
