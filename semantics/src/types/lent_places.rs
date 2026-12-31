use super::ty::Type;
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use super::unborrowed::Unborrowed;
use crate::core::ReferenceKind;

#[derive(Clone, Copy)]
pub struct LentPlaces<'p> {
    program: &'p TypedProgram,
}

impl<'p> LentPlaces<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn passes_as_is(&self, borrow: &TypedExpr) -> bool {
        let TypedExprKind::Borrow(kind, lent) = &borrow.kind else {
            return false;
        };
        let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &lent.kind else {
            return false;
        };
        let refers_to_the_reference = borrow.ty.reference_depth() > lent.ty.reference_depth();
        self.program.ownership.parameter_modes.borrows(*binding)
            && !refers_to_the_reference
            && matches!(
                (kind, &lent.ty),
                (ReferenceKind::Shared, Type::Ref(..)) | (ReferenceKind::Mutable, Type::Mut(..))
            )
    }

    pub fn lends_field(&self, owner: &Type, field: &str, read: &Type) -> bool {
        let holds_its_reference = || {
            self.declared_field(owner, field)
                .is_some_and(|declared| declared.is_reference())
        };
        read.is_reference() && !Self::reads_through_getter(owner) && !holds_its_reference()
    }

    pub fn reads_through_getter(owner: &Type) -> bool {
        matches!(Unborrowed::of(owner), Type::Generic(_))
    }

    pub fn declared_field(&self, owner: &Type, field: &str) -> Option<Type> {
        let Type::Named(binding, arguments) = Unborrowed::of(owner) else {
            return None;
        };
        let types = self.program.declarations.types();
        if Some(*binding) == types.rust_types().pair_binding() {
            return arguments.get(field.parse::<usize>().ok()?).cloned();
        }
        let declared = types.structs().get(*binding)?;
        declared.instantiated_field(field, arguments)
    }
}
