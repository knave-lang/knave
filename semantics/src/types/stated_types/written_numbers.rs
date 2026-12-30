use crate::core::{PrimitiveType, TypeExpr, TypeExprKind};
use crate::types::ty::Type;

#[derive(Default)]
pub(super) struct WrittenNumbers {
    primitives: Vec<PrimitiveType>,
}

impl WrittenNumbers {
    pub(super) fn of(written: &TypeExpr) -> Self {
        let mut numbers = Self::default();
        numbers.add(written);
        numbers
    }

    pub(super) fn include(&self, ty: &Type) -> bool {
        matches!(ty, Type::Primitive(primitive) if self.primitives.contains(primitive))
    }

    fn add(&mut self, written: &TypeExpr) {
        match written.kind() {
            TypeExprKind::Primitive(primitive) => self.primitives.push(*primitive),
            TypeExprKind::Named(_, arguments) => self.add_each(arguments),
            TypeExprKind::Function(_, parameters, result) => {
                self.add_each(parameters);
                self.add(result);
            }
            TypeExprKind::Reference(_, _, inner) | TypeExprKind::Where(_, inner) => self.add(inner),
            TypeExprKind::With(left, right) => {
                self.add(left);
                self.add(right);
            }
            TypeExprKind::Hole | TypeExprKind::Trait(_) => {}
        }
    }

    fn add_each(&mut self, written: &[TypeExpr]) {
        for part in written {
            self.add(part);
        }
    }
}
