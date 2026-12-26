use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use super::passed_value::PassedValue;
use super::stored_parts::StoredParts;
use crate::core::{BindingId, FieldLabel};
use crate::ownership::subtree::Subtree;
use crate::types::{
    PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct ReferenceCoercions<'p> {
    program: &'p TypedProgram,
    bound_depths: OnceCell<FxHashMap<BindingId, usize>>,
}

impl<'p> ReferenceCoercions<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            bound_depths: OnceCell::new(),
        }
    }

    pub fn references_copied_away_by(&self, value: &TypedExpr) -> Option<usize> {
        let depth = self.depth_before_coercion(value)?;
        Some(PassedValue::references_left_of(depth, &value.ty))
    }

    fn depth_before_coercion(&self, value: &TypedExpr) -> Option<usize> {
        match &value.kind {
            TypedExprKind::Control(control) => {
                let results = control.results();
                let depths = results.iter().map(|result| result.ty.reference_depth());
                Some(depths.max().unwrap_or_default())
            }
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.bound_depth(*binding),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.stored_depth(&owner.ty, label)
            }
            TypedExprKind::Deref(reference) => Some(reference.ty.referent().reference_depth()),
            TypedExprKind::Try { value, .. } => Self::payload_depth(&value.ty),
            _ => Self::called_depth(value),
        }
    }

    fn bound_depth(&self, binding: BindingId) -> Option<usize> {
        self.bound_depths
            .get_or_init(|| self.depths_of_binders())
            .get(&binding)
            .copied()
    }

    fn depths_of_binders(&self) -> FxHashMap<BindingId, usize> {
        (self.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| Subtree::of(&definition.value))
            .flat_map(TypedExpr::binders)
            .map(|binder| (binder.binding, binder.ty.reference_depth()))
            .collect()
    }

    fn stored_depth(&self, owner: &Type, label: &FieldLabel) -> Option<usize> {
        let stored = StoredParts::new(self.program.declarations.types());
        Some(stored.part(owner, label)?.reference_depth())
    }

    fn payload_depth(result: &Type) -> Option<usize> {
        match result {
            Type::Named(_, arguments) => Some(arguments.first()?.reference_depth()),
            _ => None,
        }
    }

    fn called_depth(value: &TypedExpr) -> Option<usize> {
        let Some(call) = PassedCall::of(value) else {
            return Some(value.ty.reference_depth());
        };
        match &call.callee.ty {
            Type::Function(_, _, result) => Some(result.reference_depth()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ReferenceCoercions;
    use crate::ownership::lambda_source::LambdaSource;

    struct CoercedFixture {
        source: LambdaSource,
    }

    impl CoercedFixture {
        const SOURCE: &str = "
            (defn parts (text) (the (vec (ref str)) (collect (split text \",\"))))
            (defn tried (text)
              (local (payload (ref str)) (try (get (parts text) 0)))
              (some (len payload)))
            (defn main ()
              (local text \"a,b\")
              (local (block (ref str)) (do (println 1) (at (parts text) 0)))
              (local (branch (ref str)) (if (> (len text) 1) (at (parts text) 0) (at (parts text) 1)))
              (local (call (ref str)) (unwrap (get (parts text) 0)))
              (local element (at (parts text) 0))
              (local copied (deref element))
              (local (dereferenced (ref str)) (deref (ref element)))
              (local (read (ref str)) element)
              (local both (pair element 1))
              (local (part (ref str)) (first both))
              (local whole (first both))
              (println block branch call element copied dereferenced read part whole (unwrap (tried text))))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::SOURCE),
            }
        }

        fn copied(&self, local: &str) -> Option<usize> {
            ReferenceCoercions::new(self.source.program())
                .references_copied_away_by(self.source.bound(local))
        }
    }

    #[test]
    fn a_value_is_copied_out_of_the_references_that_its_place_does_not_have() {
        let fixture = CoercedFixture::new();
        for local in [
            "block",
            "branch",
            "call",
            "dereferenced",
            "payload",
            "read",
            "part",
        ] {
            assert_eq!(fixture.copied(local), Some(1), "{local}");
        }
    }

    #[test]
    fn a_value_that_keeps_its_type_is_copied_out_of_none() {
        let fixture = CoercedFixture::new();
        for local in ["text", "element", "copied", "both", "whole"] {
            assert_eq!(fixture.copied(local), Some(0), "{local}");
        }
    }
}
