use super::declared_part::DeclaredPart;
use super::declared_parts::DeclaredParts;
use super::stored_parts::StoredParts;
use crate::core::BindingId;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct FieldReferences<'p> {
    program: &'p TypedProgram,
}

impl<'p> FieldReferences<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn absent_from(&self, read: &TypedExpr) -> usize {
        let stored = StoredParts::new(self.program.declarations.types());
        if stored.give_a_reference_to(read) {
            let beyond = stored.references_beyond_the_part_read_by(read);
            (beyond.and_then(|count| usize::try_from(count).ok())).unwrap_or_default()
        } else {
            0
        }
    }

    pub fn part_read_by(&self, read: &TypedExpr) -> Option<DeclaredPart<'p>> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &read.kind else {
            return None;
        };
        let owner = Self::declared_type(&owner.ty)?;
        DeclaredParts::new(self.program).of_field(owner, label)
    }

    pub fn parts_holding_a_borrow(
        &self,
        owner: &Type,
        holds_a_borrow: impl Fn(&Type) -> bool,
    ) -> Vec<(&'p str, DeclaredPart<'p>)> {
        let Some(found) = self.program.declarations.types().structs().behind(owner) else {
            return Vec::new();
        };
        found
            .definition
            .fields
            .iter()
            .filter(|(_, ty)| holds_a_borrow(&found.definition.instantiated(ty, found.arguments)))
            .map(|(field, ty)| {
                let owner = found.binding;
                (field.as_ref(), DeclaredPart::new(owner, ty))
            })
            .collect()
    }

    fn declared_type(ty: &Type) -> Option<BindingId> {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::declared_type(inner),
            Type::Named(named, _) => Some(*named),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FieldReferences;
    use crate::ownership::lambda_source::LambdaSource;

    #[test]
    fn a_borrow_of_an_owned_field_has_every_reference_of_its_type() {
        let source = LambdaSource::new(
            "(defstruct (shelf t) :items t)
            (defn main ()
              (local items (vec 1))
              (local stored (:items (->shelf :items (ref items))))
              (local owned (:items (->shelf :items (vec 1))))
              (println 1))",
        );
        let references = FieldReferences::new(source.program());
        assert_eq!(references.absent_from(source.bound("stored")), 1);
        assert_eq!(references.absent_from(source.bound("owned")), 0);
    }
}
