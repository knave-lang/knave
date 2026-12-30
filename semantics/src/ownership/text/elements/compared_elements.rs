use crate::ownership::text::callee_scheme::CalleeScheme;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::type_path::TypePath;
use crate::ownership::text::walk_context::WalkContext;
use crate::types::{Bound, GenericBinding, GenericId, Type, TypedExpr};

pub struct ComparedElements<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    call: &'c TypedExpr,
}

struct ComparedElement {
    collection: GenericId,
    element: TypePath,
    compared: GenericId,
}

impl<'c, 'w, 'p> ComparedElements<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, call: &'c TypedExpr) -> Self {
        Self { context, call }
    }

    pub fn unite(self, scheme: &CalleeScheme<'_>, instantiated: &Type) {
        for found in self.found(scheme, instantiated) {
            let site = self.context.scope().site(self.call);
            let variable = |generic| SlotOwner::Variable(site, generic);
            let element = Slot::new(variable(found.collection), found.element);
            let nodes = self.context.nodes();
            let element = nodes.node(element);
            let compared = nodes.node(Slot::from(variable(found.compared)));
            nodes.unite(compared, element);
        }
    }

    fn found(&self, scheme: &CalleeScheme<'_>, instantiated: &Type) -> Vec<ComparedElement> {
        let bounds = scheme.bounds().with_a_generic_argument();
        if bounds.is_empty() {
            return Vec::new();
        }
        let bound_types = GenericBinding::of(scheme.declared(), instantiated).into_bound();
        (bounds.into_iter())
            .filter_map(|(collection, bound, compared)| {
                let held = bound_types.get(&collection)?.innermost_referent();
                Some(ComparedElement {
                    collection,
                    element: self.element_of(bound, held)?,
                    compared,
                })
            })
            .collect()
    }

    fn element_of(&self, bound: &Bound, collection: &Type) -> Option<TypePath> {
        let traits = self.context.scope().program().traits();
        (traits.rows_for(bound, collection)).find_map(|row| {
            let argument = row.argument.as_ref()?;
            let Type::Named(_, parts) = &row.scheme.body else {
                return None;
            };
            let part = parts.iter().position(|part| part == argument)?;
            Some(TypePath::default().child(part))
        })
    }
}
