mod access;
mod argument_flows;
mod argument_view;
mod assignment_flows;
mod assoc_flows;
mod binding_owners;
mod body_flows;
mod branch_views;
mod call_flows;
mod call_result_reads;
mod call_results;
mod call_target;
mod call_views;
mod callee;
mod callee_scheme;
mod class_role;
mod closure_slots;
mod compound_queries;
mod construction_flows;
mod elements;
mod enum_payloads;
mod escaping_parameters;
mod fields;
mod flow;
#[cfg(test)]
mod flow_fixture;
mod flow_graph;
mod flow_origin;
mod function_boundaries;
mod function_slots;
mod function_value;
mod function_value_uses;
mod global_reads;
mod group_borrows;
mod group_views;
mod inline_flows;
mod inline_rust;
mod instantiation;
mod lent_text_parameters;
mod listed_section;
mod listed_slot;
mod map_queries;
mod meetings;
mod need;
mod node_id;
mod node_partition;
mod parameter_pins;
mod parameter_rule;
mod parameters;
mod path_slots;
mod pattern_flows;
mod place_writes;
mod reaching_text;
mod refusal;
mod refusal_sites;
pub mod refusals;
mod representation;
mod return_targets;
pub mod retyping;
mod scheme_position;
mod scheme_positions;
mod settled_classes;
mod short_lived_text;
mod slot;
mod slot_classes;
mod slot_listing;
mod slot_owner;
mod slot_reads;
mod source;
mod stored_parameters;
mod template_call;
mod text_decision_table;
mod text_facts;
mod text_names;
mod text_position;
mod text_program;
mod text_read;
mod text_refusals;
mod text_report;
mod text_rewrite;
mod text_traits;
mod text_types;
mod text_value;
mod text_view_node;
mod text_walk;
mod tied_argument;
mod tied_call;
mod tied_parameter;
mod tied_views;
mod trait_method_slots;
mod transfer;
mod try_flows;
mod type_path;
mod user_function;
mod value_parts;
mod variable_text;
mod view_nodes;
mod viewed_literal_arguments;
mod viewed_parameters;
mod viewed_text;
mod viewed_values;
mod walk_context;
mod walk_scope;
mod wrapped_text_slots;
mod written_bindings;

use call_results::CallResults;
use flow_graph::FlowGraph;
use function_value_uses::FunctionValueUses;
use need::Need;
use parameter_rule::ParameterRule;
use parameters::accumulated_parameters::AccumulatedParameters;
use parameters::settled_parameters::SettledParameters;
use refusal_sites::RefusalSites;
pub use refusals::refused_stores::RefusedStores;
use refusals::refused_texts::RefusedTexts;
use retyping::ProgramRetyping;
use slot::Slot;
use slot_classes::SlotClasses;
use slot_owner::SlotOwner;
use text_decision_table::TextDecisionTable;
use text_facts::TextFacts;
use text_program::TextProgram;
use text_program::rewritten_functions::RewrittenFunctions;
use text_refusals::TextRefusals;
use text_report::TextReport;
pub use text_rewrite::TextRewrite;
use text_walk::TextWalk;
use viewed_parameters::ViewedParameters;
use wrapped_text_slots::WrappedTextSlots;

use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::source::SourceMap;
use crate::types::{TypedDefinition, TypedExprKind, TypedProgram};

pub struct TextDecisions<'p> {
    program: TextProgram<'p>,
}

impl<'p> TextDecisions<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program: TextProgram::of(program, Rc::new(RewrittenFunctions::of(program))),
        }
    }

    pub fn among(program: &'p TypedProgram, functions: &Rc<RewrittenFunctions>) -> Self {
        Self {
            program: TextProgram::of(program, Rc::clone(functions)),
        }
    }

    pub fn viewed_parameters(
        &self,
        lent: &FxHashSet<BindingId>,
        wrapped: &WrappedTextSlots,
    ) -> FxHashSet<BindingId> {
        let views = LentParameterViews {
            type_walk: TextWalk::of_types(&self.program),
            lent,
            wrapped,
        };
        let unwrapped = FunctionValueUses::unwrapped_in(&self.program);
        let mut viewed = FxHashSet::default();
        loop {
            let found: FxHashSet<BindingId> = (self.program.definitions().rewritten_by_user())
                .filter(|definition| !unwrapped.contains(&definition.binding))
                .flat_map(|definition| views.viewed_in(definition, &viewed))
                .collect();
            if found.len() == viewed.len() {
                return found;
            }
            viewed = found;
        }
    }

    pub fn retype(
        program: &mut TypedProgram,
        settled: &SettledParameters,
        functions: &Rc<RewrittenFunctions>,
    ) -> Result<(), Diagnostics> {
        Self::retype_needing(program, (settled, functions), Vec::new())
    }

    fn retype_needing(
        program: &mut TypedProgram,
        (settled, functions): (&SettledParameters, &Rc<RewrittenFunctions>),
        mut needs: Vec<(Slot, Need)>,
    ) -> Result<(), Diagnostics> {
        let text = TextProgram::of(program, Rc::clone(functions));
        let (mut graph, listing) = TextWalk::beside_views(&text, settled.viewed());
        for parameter in settled.viewed() {
            graph
                .nodes_mut()
                .pin(Slot::from(SlotOwner::Parameter(*parameter)), Need::View);
        }
        for (element, need) in &needs {
            graph.nodes_mut().pin(element.clone(), *need);
        }
        Self::own_accumulated_parameters(&mut graph);
        let classes = SlotClasses::new(
            &graph,
            ParameterRule::Settled(settled.beside_checked_views(program)),
        );
        let calls = CallResults::of(&graph, &classes);
        let facts = TextFacts::spread(&classes, &calls);
        let table = TextDecisionTable::decide(&graph, &classes, (&facts, &listing));
        let unsettled = table.unsettled(&classes);
        if !unsettled.is_empty() {
            let slots = unsettled.into_iter();
            needs.extend(slots.map(|(element, need)| (graph.nodes().slot(element).clone(), need)));
            return Self::retype_needing(program, (settled, functions), needs);
        }
        let text_refusals = TextRefusals::new(&classes, &facts, &table);
        let mut found = text_refusals.found();
        found.extend(text_refusals.literals_beside_owned_text());
        let refusals = RefusalSites::new(&classes, &facts).placed(found);
        let refused =
            RefusedTexts::new((&classes, &facts), &table, text.names()).diagnostics(&refusals);
        let sites = Rc::clone(text.sites());
        ProgramRetyping::new((&table, functions), &listing, sites).apply(program);
        refused.into_result(())
    }

    pub fn report(&self, sources: &SourceMap) -> String {
        let (mut graph, listing) = TextWalk::of(&self.program);
        Self::own_accumulated_parameters(&mut graph);
        let classes = SlotClasses::new(&graph, ParameterRule::WholeProgram);
        let calls = CallResults::of(&graph, &classes);
        let facts = TextFacts::spread(&classes, &calls);
        let table = TextDecisionTable::decide(&graph, &classes, (&facts, &listing));
        let found = TextRefusals::new(&classes, &facts, &table).found();
        let refusals = RefusalSites::new(&classes, &facts).placed(found);
        TextReport::new(&self.program, &table, &refusals).written(&listing, sources)
    }

    fn own_accumulated_parameters(graph: &mut FlowGraph) {
        for parameter in AccumulatedParameters::of(graph).found() {
            graph
                .nodes_mut()
                .pin(Slot::from(SlotOwner::Parameter(parameter)), Need::Owned);
        }
    }
}

struct LentParameterViews<'v, 'p> {
    type_walk: TextWalk<'v, 'p>,
    lent: &'v FxHashSet<BindingId>,
    wrapped: &'v WrappedTextSlots,
}

impl LentParameterViews<'_, '_> {
    fn viewed_in(
        &self,
        definition: &TypedDefinition,
        viewed: &FxHashSet<BindingId>,
    ) -> FxHashSet<BindingId> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return FxHashSet::default();
        };
        let lent_parameters: FxHashSet<BindingId> = (lambda.params.iter())
            .map(|parameter| parameter.binding)
            .filter(|binding| self.lent.contains(binding))
            .collect();
        if lent_parameters.is_subset(viewed) {
            return lent_parameters;
        }
        let graph = self
            .type_walk
            .function_graph(definition, lambda, &lent_parameters);
        ViewedParameters::new(&graph, (&lent_parameters, viewed), self.wrapped).decided()
    }
}
