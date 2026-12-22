use super::TypeShape;
use crate::types::ty::Type;
use crate::types::typed::{
    Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub(super) struct EmittedArguments<'p> {
    program: &'p TypedProgram,
}

impl<'p> EmittedArguments<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn type_of(&self, argument: &TypedArgument) -> Type {
        let value = self.value_type(&argument.value);
        match argument.borrow {
            Borrow::Deref(levels) | Borrow::Collapse(levels) => {
                TypeShape::of(value).referent_at(levels).clone()
            }
            Borrow::Shared if !value.is_reference() => Type::shared(value.clone()),
            Borrow::Mutable if !value.is_reference() => Type::mutable(value.clone()),
            _ => value.clone(),
        }
    }

    fn value_type<'e>(&self, value: &'e TypedExpr) -> &'e Type {
        match &value.kind {
            TypedExprKind::Borrow(_, lent) if self.is_lent_as_is(lent) => &lent.ty,
            _ => &value.ty,
        }
    }

    fn is_lent_as_is(&self, lent: &TypedExpr) -> bool {
        lent.ty.is_reference() && !self.holds_its_reference(lent)
    }

    fn holds_its_reference(&self, lent: &TypedExpr) -> bool {
        match &lent.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                !self.program.ownership.parameter_modes.borrows(*binding)
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => self
                .declared_field(&owner.ty, &label.name)
                .is_some_and(|declared| declared.is_reference()),
            _ => false,
        }
    }

    fn declared_field(&self, owner: &Type, name: &str) -> Option<Type> {
        let Type::Named(binding, arguments) = owner.innermost_referent() else {
            return None;
        };
        let declared = self.program.declarations.types().structs().get(*binding)?;
        declared.instantiated_field(name, arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::EmittedArguments;
    use crate::core::{PrimitiveType, ReferenceKind};
    use crate::types::ty::Type;
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct ArgumentFixture {
        typed: TypedProgramFixture,
    }

    impl ArgumentFixture {
        const SOURCE: &str = "
            (defstruct (tag a) :value a)
            (defn lent ((t (ref (tag (ref int))))) (local value (:value t)) value)
            (defn main ())";

        fn new() -> Self {
            Self {
                typed: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn int() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn field_read(&self, ty: Type) -> TypedExpr {
            let read = self.typed.last_let_value("lent").clone();
            TypedExpr { ty, ..read }
        }

        fn passed(&self, ty: Type, borrow: Borrow) -> Type {
            self.emitted(self.field_read(ty), borrow)
        }

        fn borrowed(&self, lent: TypedExpr) -> Type {
            let value = TypedExpr {
                ty: Type::shared(lent.ty.clone()),
                span: lent.span,
                kind: TypedExprKind::Borrow(ReferenceKind::Shared, Box::new(lent)),
            };
            self.emitted(value, Borrow::None)
        }

        fn emitted(&self, value: TypedExpr, borrow: Borrow) -> Type {
            let argument = TypedArgument { value, borrow };
            EmittedArguments::new(self.typed.program()).type_of(&argument)
        }
    }

    #[test]
    fn a_lent_value_is_passed_behind_one_reference() {
        let fixture = ArgumentFixture::new();
        let int = ArgumentFixture::int();
        let shared = fixture.passed(int.clone(), Borrow::Shared);
        let mutable = fixture.passed(int.clone(), Borrow::Mutable);
        assert_eq!(shared, Type::shared(int.clone()));
        assert_eq!(mutable, Type::mutable(int));
    }

    #[test]
    fn a_reference_is_lent_as_it_is() {
        let fixture = ArgumentFixture::new();
        let shared = Type::shared(ArgumentFixture::int());
        let mutable = Type::mutable(ArgumentFixture::int());
        assert_eq!(fixture.passed(shared.clone(), Borrow::Shared), shared);
        assert_eq!(fixture.passed(mutable.clone(), Borrow::Mutable), mutable);
    }

    #[test]
    fn a_dereferenced_argument_loses_its_layers() {
        let fixture = ArgumentFixture::new();
        let int = ArgumentFixture::int();
        let nested = Type::shared(Type::shared(int.clone()));
        assert_eq!(fixture.passed(nested.clone(), Borrow::Deref(2)), int);
        assert_eq!(
            fixture.passed(nested, Borrow::Collapse(1)),
            Type::shared(int)
        );
    }

    #[test]
    fn a_borrow_of_a_field_that_holds_a_reference_adds_a_layer() {
        let fixture = ArgumentFixture::new();
        let held = Type::shared(ArgumentFixture::int());
        let read = fixture.field_read(held.clone());
        assert_eq!(fixture.borrowed(read), Type::shared(held));
    }
}
