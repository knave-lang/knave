use crate::types::{Type, TypeVar, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct RustTemplateLocal<'a> {
    program: &'a TypedProgram,
}

impl<'a> RustTemplateLocal<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn annotated(&self, binder: TypedBinder, value: &TypedExpr) -> TypedBinder {
        if binder.annotated {
            return binder;
        }
        match self.written_type(&binder.ty) {
            Some(ty) if Self::ends_in_rust_template(value) => TypedBinder {
                annotated: true,
                ty,
                ..binder
            },
            _ => binder,
        }
    }

    fn ends_in_rust_template(value: &TypedExpr) -> bool {
        match &value.let_block_value().unwrap_or(value).kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(_)) => true,
            TypedExprKind::Control(control) => control
                .results()
                .into_iter()
                .any(Self::ends_in_rust_template),
            _ => false,
        }
    }

    fn written_type(&self, bound: &Type) -> Option<Type> {
        let rust_types = self.program.declarations.types().rust_types();
        match bound {
            Type::Named(vector, items) if rust_types.is_vector(*vector) => {
                let items: Option<Vec<Type>> = items.iter().map(Self::written_borrow).collect();
                items.map(|items| Type::Named(*vector, items))
            }
            _ => None,
        }
    }

    fn written_borrow(item: &Type) -> Option<Type> {
        match item {
            Type::Ref(_, referent) if referent.is_held_as_view() => None,
            Type::Ref(..) if item.holds_function() => Some(Self::borrow_of_unnamed_type()),
            Type::Ref(..) => Some(item.clone()),
            _ => None,
        }
    }

    fn borrow_of_unnamed_type() -> Type {
        Type::shared(Type::Var(TypeVar::new(0)))
    }
}
