use rustc_hash::FxHashSet;

use super::flow_graph::FlowGraph;
use super::flow_origin::FlowOrigin;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::stored_parameters::StoredParameters;
use super::text_position::TextPositions;
use super::text_program::TextProgram;
use super::text_value::TextValue;
use crate::core::BindingId;
use crate::types::{Type, TypedDefinition, TypedLambda};

pub struct FunctionBoundaries<'b, 'p> {
    program: &'b TextProgram<'p>,
    function: &'b TypedDefinition,
    lambda: &'b TypedLambda,
}

impl<'b, 'p> FunctionBoundaries<'b, 'p> {
    pub fn new(
        program: &'b TextProgram<'p>,
        function: &'b TypedDefinition,
        lambda: &'b TypedLambda,
    ) -> Self {
        Self {
            program,
            function,
            lambda,
        }
    }

    pub fn seed(&self, graph: &mut FlowGraph) {
        let read_only = self.read_only_parameters(graph);
        let seeds: Vec<(Slot, ReachingText)> = (graph.nodes().partition().classes().values())
            .flatten()
            .map(|node| graph.nodes().slot(*node))
            .filter_map(|slot| {
                let read_only = (slot.parameter()).is_some_and(|own| read_only.contains(&own));
                let emitted = self.emitted_text(slot)?;
                let handed = if read_only && emitted == ReachingText::OWNED {
                    ReachingText::BORROWED
                } else {
                    emitted
                };
                Some((slot.clone(), handed))
            })
            .collect();
        for (slot, text) in seeds {
            let given = TextValue::from(Source::Text(text), self.function.span);
            graph.receive(&slot, &given, FlowOrigin::Written);
        }
    }

    fn read_only_parameters(&self, graph: &FlowGraph) -> FxHashSet<BindingId> {
        let parameters = StoredParameters::new(graph, graph.nodes().partition().classes());
        let mut taken = parameters.find();
        taken.extend(parameters.kept_in_elements());
        taken.extend(parameters.moved_beside_lent_text());
        (self.lambda.params.iter())
            .map(|parameter| parameter.binding)
            .filter(|binding| !taken.contains(binding))
            .collect()
    }

    fn emitted_text(&self, slot: &Slot) -> Option<ReachingText> {
        let owner = slot.owner();
        let ty = self.emitted_type(owner)?;
        let position = (TextPositions::of(&ty).into_iter())
            .find(|position| Slot::new(owner.clone(), position.path.clone()) == *slot)?;
        Self::text_held_by(position.written)
    }

    fn text_held_by(written: Representation) -> Option<ReachingText> {
        match written {
            Representation::Owned => Some(ReachingText::OWNED),
            Representation::View => Some(ReachingText::BORROWED),
            Representation::StaticView => Some(ReachingText::STATIC),
            Representation::Mixed => Some(ReachingText::OWNED.with(ReachingText::STATIC)),
            Representation::Lent => Some(ReachingText::LENT),
            Representation::LentMixed => Some(ReachingText::LENT_MIXED),
            Representation::Mutable | Representation::Generic => None,
        }
    }

    fn emitted_type(&self, owner: &SlotOwner) -> Option<Type> {
        match owner {
            SlotOwner::Result(callee) => self.callee_result(*callee),
            SlotOwner::Parameter(parameter) => self.own_parameter(*parameter),
            SlotOwner::Global(global) => self.global(*global),
            SlotOwner::Field(owner, name) => self.field(*owner, name),
            SlotOwner::TraitMethod(declared) => self.trait_method_result(*declared),
            _ => None,
        }
    }

    fn global(&self, global: BindingId) -> Option<Type> {
        Some(self.program.definitions().get(global)?.value.ty.clone())
    }

    fn trait_method_result(&self, declared: BindingId) -> Option<Type> {
        Some(
            self.program
                .definitions()
                .get(declared)?
                .scheme
                .body
                .clone(),
        )
    }

    fn own_parameter(&self, parameter: BindingId) -> Option<Type> {
        (self.lambda.params.iter())
            .find(|own| own.binding == parameter)
            .map(|own| own.ty.clone())
    }

    fn callee_result(&self, callee: BindingId) -> Option<Type> {
        if callee == self.function.binding {
            return None;
        }
        match &self.program.definitions().get(callee)?.value.ty {
            Type::Function(_, _, result) => Some((**result).clone()),
            _ => None,
        }
    }

    fn field(&self, owner: BindingId, name: &str) -> Option<Type> {
        let types = self.program.types();
        let Some((_, structure)) = types.fields().structure_of(&Type::Named(owner, Vec::new()))
        else {
            return types.payloads().labeled(owner, name).cloned();
        };
        (structure.fields.iter())
            .find(|(field, _)| field.as_ref() == name)
            .map(|(_, ty)| ty.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::{FunctionBoundaries, ReachingText, Representation};

    #[test]
    fn each_emitted_text_type_holds_the_text_it_names() {
        let held = [
            Representation::Owned,
            Representation::View,
            Representation::StaticView,
            Representation::Mixed,
            Representation::Lent,
            Representation::LentMixed,
            Representation::Mutable,
            Representation::Generic,
        ]
        .map(FunctionBoundaries::text_held_by);
        assert_eq!(
            held,
            [
                Some(ReachingText::OWNED),
                Some(ReachingText::BORROWED),
                Some(ReachingText::STATIC),
                Some(ReachingText::OWNED.with(ReachingText::STATIC)),
                Some(ReachingText::LENT),
                Some(ReachingText::LENT_MIXED),
                None,
                None,
            ]
        );
    }
}
