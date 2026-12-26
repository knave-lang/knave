use super::impl_search::ImplSearch;
use super::impl_selection::ImplSelection;
use crate::core::BindingId;
use crate::types::boxed_object_bounds::BoxedObjectBounds;
use crate::types::declarations::Declarations;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub(in crate::types) struct ImplSelector<'c> {
    declarations: &'c Declarations,
}

impl<'c> ImplSelector<'c> {
    pub(in crate::types) fn new(declarations: &'c Declarations) -> Self {
        Self { declarations }
    }

    pub(in crate::types) fn record(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(function, selected)) = &mut expr.kind {
            *selected = self.of_global(*function, &expr.ty);
        }
    }

    fn of_global(&self, function: BindingId, called: &Type) -> Option<ImplSelection> {
        let method = self.declarations.traits().methods().get(&function)?;
        let self_place = method.self_place.as_ref();
        let implementor = self_place.and_then(|place| place.implementor(called));
        Some(implementor.map_or(ImplSelection::NotFound, |implementor| {
            self.of_implementor(method.trait_binding, implementor)
        }))
    }

    fn of_implementor(&self, trait_binding: BindingId, implementor: &Type) -> ImplSelection {
        let projections = self.declarations.traits().table().projections();
        let implementor = projections.normalize_deep(implementor);
        let mut behind_borrows = std::iter::successors(Some(&implementor), |held| {
            held.is_reference().then(|| held.referent())
        });
        behind_borrows
            .find_map(|held| self.covering(trait_binding, held))
            .unwrap_or(ImplSelection::NotFound)
    }

    fn covering(&self, trait_binding: BindingId, implementor: &Type) -> Option<ImplSelection> {
        if let Type::Generic(parameter) = implementor {
            return Some(ImplSelection::TypeParameter(*parameter));
        }
        let boxed = BoxedObjectBounds::of(self.declarations);
        if let Some(object) = boxed.object_meeting(implementor, trait_binding) {
            return Some(ImplSelection::TraitObject(object));
        }
        let search = ImplSearch::new(self.declarations.traits());
        if let Some(found) = search.find(trait_binding, implementor) {
            return Some(ImplSelection::Written(found.position));
        }
        let in_a_row = search.is_in_a_row(trait_binding, implementor);
        in_a_row.then_some(ImplSelection::RustImpl)
    }
}
