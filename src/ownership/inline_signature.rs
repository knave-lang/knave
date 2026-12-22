use crate::core::{BindingId, ReferenceKind, RustTemplate, TypeExpr, TypeExprKind};
use crate::types::{GenericId, SyntheticTemplate, Type};

pub(super) struct InlineSignature {
    variables: Vec<BindingId>,
}

impl InlineSignature {
    pub(super) fn of(template: &RustTemplate, instantiated: &Type) -> Option<Type> {
        if SyntheticTemplate::stores_item(template) {
            let item = instantiated.parameters()?.last()?;
            return Some(Self::generic_over(item, instantiated));
        }
        Self::written(template)
    }

    fn generic_over(item: &Type, ty: &Type) -> Type {
        match ty {
            _ if ty == item => Type::Generic(GenericId::new(0)),
            Type::Function(kind, parameters, result) => {
                let parameters = parameters.iter();
                Type::Function(
                    *kind,
                    parameters
                        .map(|part| Self::generic_over(item, part))
                        .collect(),
                    result.clone(),
                )
            }
            Type::Mut(lifetime, inner) => {
                Type::Mut(*lifetime, Box::new(Self::generic_over(item, inner)))
            }
            Type::Named(name, parts) => {
                let parts = parts.iter();
                Type::Named(
                    *name,
                    parts.map(|part| Self::generic_over(item, part)).collect(),
                )
            }
            _ => ty.clone(),
        }
    }

    fn written(template: &RustTemplate) -> Option<Type> {
        let TypeExprKind::Where(binders, body) = template.type_expr.kind() else {
            return None;
        };
        let signature = Self {
            variables: binders.iter().map(|binder| binder.variable).collect(),
        };
        Some(signature.ty(body))
    }

    fn ty(&self, written: &TypeExpr) -> Type {
        match written.kind() {
            TypeExprKind::Named(name, arguments) => match self.generic(*name) {
                Some(generic) => Type::Generic(generic),
                None => Type::Named(*name, self.types(arguments)),
            },
            TypeExprKind::Function(kind, parameters, result) => {
                Type::Function(*kind, self.types(parameters), Box::new(self.ty(result)))
            }
            TypeExprKind::Reference(ReferenceKind::Mutable, _, inner) => {
                Type::mutable(self.ty(inner))
            }
            TypeExprKind::Reference(_, _, inner) => Type::shared(self.ty(inner)),
            TypeExprKind::Primitive(primitive) => Type::Primitive(*primitive),
            _ => Type::unit(),
        }
    }

    fn types(&self, written: &[TypeExpr]) -> Vec<Type> {
        written.iter().map(|part| self.ty(part)).collect()
    }

    fn generic(&self, name: BindingId) -> Option<GenericId> {
        (self.variables.iter())
            .position(|variable| *variable == name)
            .map(GenericId::new)
    }
}
