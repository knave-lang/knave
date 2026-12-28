use crate::core::PrimitiveType;
use crate::types::owners::PlainDrop;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct PlainValues<'p> {
    program: &'p TypedProgram,
    types: PlainDrop<'p>,
}

impl<'p> PlainValues<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            types: PlainDrop::new(program),
        }
    }

    pub(super) fn include(&self, value: &TypedExpr) -> bool {
        self.types.is_plain(&Self::without_functions(&value.ty))
            && self.hold_only_plain_functions(value)
    }

    pub(super) fn leave_out_a_local_of(&self, value: &TypedExpr) -> bool {
        (value.binders().into_iter()).any(|binder| !self.types.is_plain(&binder.ty))
    }

    fn without_functions(ty: &Type) -> Type {
        match ty {
            Type::Function(..) => Type::Primitive(PrimitiveType::Unit),
            _ => ty.map_parts(Self::without_functions),
        }
    }

    fn hold_only_plain_functions(&self, value: &TypedExpr) -> bool {
        !value.ty.holds_function()
            || match &value.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(_)) => false,
                TypedExprKind::Fn(_) => self.name_only_plain_locals(value),
                TypedExprKind::Call(callee, _) => {
                    self.program.template_borrows.is_template(callee)
                        && self.hold_only_plain_functions_in_parts(value)
                }
                _ => self.hold_only_plain_functions_in_parts(value),
            }
    }

    fn hold_only_plain_functions_in_parts(&self, value: &TypedExpr) -> bool {
        (value.children().into_iter()).all(|part| self.hold_only_plain_functions(part))
    }

    fn name_only_plain_locals(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => self.types.is_plain(&value.ty),
            _ => (value.children().into_iter()).all(|part| self.name_only_plain_locals(part)),
        }
    }
}
