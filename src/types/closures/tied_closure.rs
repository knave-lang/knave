use crate::core::ClosureKind;
use crate::types::rust_types::OpaqueTypes;
use crate::types::ty::Type;
use crate::types::typed::{TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TiedForm {
    NestedFunction,
    ClosureThroughHelper,
}

pub struct TiedClosure<'e> {
    value: &'e TypedExpr,
    lambda: &'e TypedLambda,
    kind: ClosureKind,
    result: &'e Type,
    form: TiedForm,
}

impl<'e> TiedClosure<'e> {
    pub fn of(program: &TypedProgram, binder: &TypedBinder, value: &'e TypedExpr) -> Option<Self> {
        let value = value.let_block_value().unwrap_or(value);
        let (TypedExprKind::Fn(lambda), Type::Function(kind, _, result)) = (&value.kind, &value.ty)
        else {
            return None;
        };
        let lambda: &TypedLambda = lambda;
        if binder.annotated || program.ownership.regions.tied(lambda).is_empty() {
            return None;
        }
        Some(Self {
            value,
            lambda,
            kind: *kind,
            result,
            form: TiedForm::giving(result, program),
        })
    }

    pub fn value(&self) -> &'e TypedExpr {
        self.value
    }

    pub fn lambda(&self) -> &'e TypedLambda {
        self.lambda
    }

    pub fn kind(&self) -> ClosureKind {
        self.kind
    }

    pub fn result(&self) -> &'e Type {
        self.result
    }

    pub fn is_a_nested_function(&self) -> bool {
        self.form == TiedForm::NestedFunction
    }
}

impl TiedForm {
    fn giving(result: &Type, program: &TypedProgram) -> Self {
        let opaque_types = OpaqueTypes::new(program.declarations.types().rust_types());
        if opaque_types.is_opaque(result) {
            Self::NestedFunction
        } else {
            Self::ClosureThroughHelper
        }
    }
}
