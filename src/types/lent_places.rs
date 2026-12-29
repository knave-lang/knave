use super::ty::Type;
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr};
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

    pub fn passes_as_is(&self, kind: ReferenceKind, lent: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &lent.kind else {
            return false;
        };
        self.program.ownership.parameter_modes.borrows(*binding)
            && matches!(
                (kind, &lent.ty),
                (ReferenceKind::Shared, Type::Ref(..)) | (ReferenceKind::Mutable, Type::Mut(..))
            )
    }

    pub fn lends_read(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.lends_field(&owner.ty, &label.name, &read.ty)
            }
            _ => false,
        }
    }

    pub fn lends_field(&self, owner: &Type, field: &str, read: &Type) -> bool {
        let holds_a_borrow_already = || {
            self.declared_field(owner, field)
                .is_some_and(|declared| declared.is_reference() || declared.is_held_as_view())
        };
        read.is_reference() && !Self::reads_through_getter(owner) && !holds_a_borrow_already()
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

#[cfg(test)]
mod tests {
    use super::LentPlaces;
    use crate::types::TypedProgramFixture;

    struct ReadFixture {
        program: TypedProgramFixture,
    }

    impl ReadFixture {
        const SOURCE: &str = "
            (defstruct page :size int)
            (type same (where (a) (fn ((ref a)) (ref a))))
            (defn same (value) value)
            (type size-of (fn (page) int))
            (defn size-of (page) (local read (same (:size page))) (deref read))
            (defn main () (println (size-of (->page :size 1))))";

        fn new() -> Self {
            Self {
                program: TypedProgramFixture::new(Self::SOURCE),
            }
        }
    }

    #[test]
    fn a_call_is_no_read_that_lends() {
        let fixture = ReadFixture::new();
        let call = fixture.program.last_let_value("size-of");
        assert!(!LentPlaces::new(fixture.program.program()).lends_read(call));
    }
}
