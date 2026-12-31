use super::body_flows::BodyFlows;
use super::flow_graph::FlowGraph;
use super::flow_origin::FlowOrigin;
use super::function_boundaries::FunctionBoundaries;
use super::need::Need;
use super::node_id::NodeId;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::slot::Slot;
use super::slot_listing::SlotListing;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_position::TextPositions;
use super::text_program::TextProgram;
use super::text_value::TextValue;
use super::trait_method_slots::TraitMethodSlots;

use super::walk_context::WalkContext;
use super::walk_scope::WalkScope;
use crate::core::BindingId;
use crate::types::{Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedModule};
use rustc_hash::FxHashSet;

pub struct TextWalk<'w, 'p> {
    program: &'w TextProgram<'p>,
    graph: FlowGraph,
    listing: SlotListing,
    lent_parameters: Option<&'w FxHashSet<BindingId>>,
}

impl<'w, 'p> TextWalk<'w, 'p> {
    pub fn of(program: &'w TextProgram<'p>) -> (FlowGraph, SlotListing) {
        Self::empty(program).walked()
    }

    pub fn beside_views(
        program: &'w TextProgram<'p>,
        viewed: &'w FxHashSet<BindingId>,
    ) -> (FlowGraph, SlotListing) {
        let mut walk = Self::empty(program);
        walk.lent_parameters = Some(viewed);
        walk.walked()
    }

    fn empty(program: &'w TextProgram<'p>) -> Self {
        Self {
            program,
            graph: FlowGraph::default(),
            listing: SlotListing::default(),
            lent_parameters: None,
        }
    }

    fn walked(mut self) -> (FlowGraph, SlotListing) {
        self.share_field_traits();
        for module in self.program.definitions().written_modules() {
            self.walk_module(module);
        }
        (self.graph, self.listing)
    }

    fn share_field_traits(&mut self) {
        let types = self.program.types();
        for (binding, plan) in types.fields().traits().plans() {
            let Some(name) = types.fields().traits().bindings().field_of(binding) else {
                continue;
            };
            for position in TextPositions::of(&plan.read) {
                let slots = (plan.owners()).map(|owner| {
                    Slot::new(SlotOwner::Field(owner, name.clone()), position.path.clone())
                });
                let nodes: Vec<NodeId> = slots
                    .map(|slot| self.graph.nodes_mut().node(slot))
                    .collect();
                for pair in nodes.windows(2) {
                    self.graph.nodes_mut().unite(pair[0], pair[1]);
                }
            }
        }
    }

    pub fn of_types(program: &'w TextProgram<'p>) -> Self {
        let mut walk = Self::empty(program);
        for module in program.definitions().written_modules() {
            walk.list_types(module);
        }
        walk
    }

    pub fn function_graph<'f>(
        &'f self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
        lent_parameters: &'f FxHashSet<BindingId>,
    ) -> FlowGraph {
        let mut walk = TextWalk {
            program: self.program,
            graph: self.graph.clone(),
            listing: SlotListing::default(),
            lent_parameters: Some(lent_parameters),
        };
        walk.walk_function(definition.binding, lambda);
        FunctionBoundaries::new(self.program, definition, lambda).seed(&mut walk.graph);
        walk.graph
    }

    fn walk_module(&mut self, module: &TypedModule) {
        self.list_types(module);
        for definition in self.program.definitions().rewritten_in(module) {
            match &definition.value.kind {
                TypedExprKind::Fn(lambda) => self.walk_function(definition.binding, lambda),
                _ if self.program.written().is_value(definition.binding) => {
                    self.walk_value(definition.binding, &definition.value)
                }
                _ => {}
            }
        }
    }

    fn list_types(&mut self, module: &TypedModule) {
        for binding in &module.structs {
            self.list_struct(*binding);
        }
        for binding in &module.enums {
            self.list_enum(*binding);
        }
    }

    fn list_struct(&mut self, binding: BindingId) {
        let Some((_, structure)) = self
            .program
            .types()
            .fields()
            .structure_of(&Type::Named(binding, Vec::new()))
        else {
            return;
        };
        let heading = format!("struct {}", self.program.names().name(binding));
        self.listing.open(Some(heading));
        for (name, ty) in &structure.fields {
            let field = SlotOwner::Field(binding, name.clone());
            self.listing.list(&field, ty);
            if !structure.bare_text_fields.contains(name) {
                self.keep_written_view(&field, ty);
            }
        }
    }

    fn list_enum(&mut self, binding: BindingId) {
        let payloads = self.program.types().payloads();
        if payloads.enumeration(binding).is_none() {
            return;
        }
        let heading = format!("enum {}", self.program.names().name(binding));
        self.listing.open(Some(heading));
        for (is_bare_text, label, ty) in payloads.labels(binding) {
            let owner = SlotOwner::Field(binding, label);
            self.listing.list(&owner, ty);
            if !is_bare_text {
                self.keep_written_view(&owner, ty);
            }
        }
    }

    fn keep_written_view(&mut self, field: &SlotOwner, ty: &Type) {
        for position in TextPositions::of(ty) {
            if let Some(need) = Need::written(position.written) {
                self.graph
                    .nodes_mut()
                    .pin(Slot::new(field.clone(), position.path), need);
            }
        }
    }

    fn walk_value(&mut self, binding: BindingId, value: &TypedExpr) {
        let names = self.program.names();
        self.listing
            .open(Some(format!("def {}", names.name(binding))));
        let context = WalkContext::new(
            WalkScope::new(self.program, FlowOrigin::Written),
            &mut self.graph,
        );
        BodyFlows::new(context, &mut self.listing, binding).walk_value(value);
    }

    fn walk_function(&mut self, binding: BindingId, lambda: &TypedLambda) {
        let names = self.program.names();
        let origin = self.program.written().origin(binding);
        let heading = match self.program.written().trait_method(binding) {
            Some(_) => Some(format!("method {}", names.name(binding))),
            None => {
                (origin == FlowOrigin::Written).then(|| format!("defn {}", names.name(binding)))
            }
        };
        self.listing.open(heading);
        let scope =
            WalkScope::new(self.program, origin).beside_lent_parameters(self.lent_parameters);
        let context = WalkContext::new(scope, &mut self.graph);
        BodyFlows::new(context, &mut self.listing, binding).walk(lambda);
        self.share_trait_method(binding, lambda);
        if self.program.written().has_receiver(binding) {
            self.keep_receiver(lambda);
        }
    }

    fn keep_receiver(&mut self, lambda: &TypedLambda) {
        let Some(receiver) = lambda.params.first() else {
            return;
        };
        let top = TextPositions::of(&receiver.ty)
            .into_iter()
            .find(|position| position.path.is_top());
        let (need, given) = match top.map(|position| position.written) {
            Some(Representation::Owned) => (Need::Owned, ReachingText::OWNED),
            Some(Representation::View) => (Need::View, ReachingText::BORROWED),
            Some(Representation::Lent) => (Need::Lent, ReachingText::LENT),
            _ => return,
        };
        let slot = Slot::from(SlotOwner::Parameter(receiver.binding));
        let given = TextValue::from(Source::Text(given), receiver.span);
        self.graph.receive(&slot, &given, FlowOrigin::Written);
        self.graph.nodes_mut().pin(slot, need);
    }

    fn share_trait_method(&mut self, binding: BindingId, lambda: &TypedLambda) {
        let declared = self.program.written().trait_method(binding);
        let definition = self.program.definitions().get(binding);
        if let (Some(declared), Some(definition)) = (declared, definition)
            && let Type::Function(_, _, result) = &definition.value.ty
        {
            let mut context = WalkContext::new(
                WalkScope::new(self.program, FlowOrigin::Written),
                &mut self.graph,
            );
            TraitMethodSlots::new(&mut context, declared).share(binding, (lambda, result));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashSet;

    use super::TextWalk;
    use crate::ownership::text::slot_listing::SlotListing;
    use crate::ownership::text::text_program::TextProgram;
    use crate::ownership::text::text_program::rewritten_functions::RewrittenFunctions;
    use crate::typed_fixtures::TypedProgramFixture;

    struct WalkedFunctions(SlotListing);

    impl WalkedFunctions {
        fn of(source: &str) -> Self {
            let fixture = TypedProgramFixture::new(source);
            let functions = Rc::new(RewrittenFunctions::of(fixture.program()));
            let program = TextProgram::of(fixture.program(), functions);
            let (_, listing) = TextWalk::beside_views(&program, &FxHashSet::default());
            Self(listing)
        }

        fn include(&self, function: &str) -> bool {
            let heading = format!("defn {function}");
            (self.0.sections().iter()).any(|section| section.heading.as_ref() == Some(&heading))
        }
    }

    #[test]
    fn a_function_without_text_is_not_walked() {
        let walked = WalkedFunctions::of(
            "(defn add (a b) (+ a b))\n(defn greet (name) (println name))\n(defn main () (greet \"Ada\") (println (add 1 2)))",
        );
        assert!(walked.include("greet"));
        assert!(!walked.include("add"));
    }
}
