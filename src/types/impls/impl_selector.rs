use super::impl_search::ImplSearch;
use super::impl_selection::ImplSelection;
use super::method_implementor::MethodImplementor;
use crate::core::BindingId;
use crate::types::boxed_object_bounds::BoxedObjectBounds;
use crate::types::declarations::Declarations;
use crate::types::schemes::Schemes;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct ImplSelector<'c> {
    declarations: &'c Declarations,
    schemes: &'c Schemes,
}

impl<'c> ImplSelector<'c> {
    pub(in crate::types) fn new(declarations: &'c Declarations, schemes: &'c Schemes) -> Self {
        Self {
            declarations,
            schemes,
        }
    }

    pub(in crate::types) fn record(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(function, selected)) = &mut expr.kind {
            *selected = self.of_method(*function, &expr.ty);
        }
    }

    fn of_method(&self, function: BindingId, called: &Type) -> Option<ImplSelection> {
        let method = self.declarations.traits().methods().get(&function)?;
        let implementor = match method.receiver {
            Some(_) => {
                let receiver = called.parameters()?.first()?;
                receiver.referent().innermost_referent().clone()
            }
            None => {
                let scheme = self.schemes.scheme(function)?;
                MethodImplementor::new(scheme, method.trait_binding).at(called)?
            }
        };
        let projections = self.declarations.traits().table().projections();
        Some(self.of_implementor(
            method.trait_binding,
            &projections.normalize_deep(&implementor),
        ))
    }

    fn of_implementor(&self, trait_binding: BindingId, implementor: &Type) -> ImplSelection {
        if let Type::Generic(parameter) = implementor {
            return ImplSelection::TypeParameter(*parameter);
        }
        let boxed = BoxedObjectBounds::of(self.declarations);
        if let Some(object) = boxed.object_meeting(implementor, trait_binding) {
            return ImplSelection::TraitObject(object);
        }
        ImplSearch::new(self.declarations.traits())
            .find(trait_binding, implementor)
            .map_or(ImplSelection::Provided, |found| {
                ImplSelection::Written(found.position)
            })
    }
}
