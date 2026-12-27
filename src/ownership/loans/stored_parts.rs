use crate::core::BindingId;
use crate::ownership::part_types::PartTypes;
use crate::types::{Type, TypeDeclarations, TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct StoredParts<'r> {
    types: &'r TypeDeclarations,
}

impl<'r> StoredParts<'r> {
    pub fn new(types: &'r TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn give_a_reference_to(&self, read: &TypedExpr) -> bool {
        self.part_read_by(read)
            .is_some_and(|part| part.is_reference())
    }

    pub fn give_a_shared_reference_to(&self, read: &TypedExpr) -> bool {
        matches!(self.part_read_by(read), Some(Type::Ref(..)))
    }

    pub fn references_beyond_the_part_read_by(&self, read: &TypedExpr) -> Option<isize> {
        let stored = self.part_read_by(read)?.reference_depth();
        Some(read.ty.reference_depth().cast_signed() - stored.cast_signed())
    }

    pub fn part_read_by(&self, read: &TypedExpr) -> Option<Type> {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                PartTypes::new(self.types).at(Self::behind_references(&owner.ty), label)
            }
            _ => None,
        }
    }

    pub fn struct_behind(&self, owner: &Type) -> Option<BindingId> {
        self.types
            .structs()
            .behind(owner)
            .map(|found| found.binding)
    }

    pub fn behind_references(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::behind_references(inner),
            _ => ty,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StoredParts;
    use crate::ownership::lambda_source::LambdaSource;

    #[test]
    fn a_read_counts_the_references_that_its_declared_part_does_not_have() {
        let source = LambdaSource::new(
            "(defstruct (shelf t) :items t)
            (defn main ()
              (local items (vec 1))
              (local stored (:items (->shelf :items (ref items))))
              (local owned (:items (->shelf :items (vec 1))))
              (local paired (first (pair (ref items) 1)))
              (local (coerced (ref str)) (first (pair (ref \"a\") 1)))
              (println 1))",
        );
        let stored = StoredParts::new(source.program().declarations.types());
        let beyond = |name| stored.references_beyond_the_part_read_by(source.bound(name));
        assert_eq!(beyond("stored"), Some(1));
        assert_eq!(beyond("owned"), Some(1));
        assert_eq!(beyond("paired"), Some(0));
        assert_eq!(beyond("coerced"), Some(-1));
        assert_eq!(beyond("items"), None);
    }
}
