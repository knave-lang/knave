use crate::ownership::text::fields::field_arguments::FieldArguments;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_position::TextPositions;
use crate::ownership::text::type_path::TypePath;
use crate::ownership::text::walk_context::WalkContext;
use crate::types::{Bound, Type};

pub struct FieldTraitArguments<'t> {
    bounds: Vec<&'t Bound>,
    given: &'t Type,
}

impl<'t> FieldTraitArguments<'t> {
    pub fn new(bounds: Vec<&'t Bound>, given: &'t Type) -> Self {
        Self { bounds, given }
    }

    pub fn share(&self, context: &mut WalkContext<'_, '_>, variable: &Slot) {
        for (argument, field) in self.shared(context) {
            let argument = context.nodes().node(variable.nested(&argument));
            let field = context.nodes().node(field);
            context.nodes().unite(argument, field);
        }
    }

    fn shared(&self, context: &WalkContext<'_, '_>) -> Vec<(TypePath, Slot)> {
        let types = context.scope().program().types();
        let Some((_, structure)) = types.fields().structure_of(self.given) else {
            return Vec::new();
        };
        let traits = types.fields().traits();
        (traits.plans())
            .filter(|(binding, _)| self.bounds.iter().any(|bound| bound.binding == *binding))
            .filter_map(|(binding, plan)| {
                let label = traits.bindings().field_of(binding)?;
                let owner = SlotOwner::Field(plan.first_owner()?, label.clone());
                let (_, ty) = (structure.fields.iter()).find(|(name, _)| **name == **label)?;
                let arguments = FieldArguments::of(&structure.params, ty);
                Some(
                    TextPositions::of(&plan.read)
                        .into_iter()
                        .filter_map(move |position| {
                            let argument = arguments.argument_path(&position.path)?;
                            Some((argument, Slot::new(owner.clone(), position.path)))
                        }),
                )
            })
            .flatten()
            .collect()
    }
}
