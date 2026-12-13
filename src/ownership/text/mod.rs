mod access;
mod argument_flows;
mod assoc_flows;
mod binding_owners;
mod body_flows;
mod call_flows;
mod call_result_reads;
mod call_results;
mod call_target;
mod callee;
mod callee_scheme;
mod class_role;
mod class_scope;
mod closure_slots;
mod compound_queries;
mod construction_flows;
mod enum_payloads;
mod escaping_parameters;
mod flow;
#[cfg(test)]
mod flow_fixture;
mod flow_graph;
mod flow_origin;
mod function_slots;
mod function_value;
mod global_reads;
mod inline_flows;
mod inline_rust;
mod instantiation;
mod lent_text_parameters;
mod listed_section;
mod listed_slot;
mod map_queries;
mod need;
mod node_id;
mod node_partition;
mod parameter_pins;
mod pattern_flows;
mod place_writes;
mod reached_classes;
mod reaching_text;
mod refusal;
mod refusal_sites;
mod representation;
mod return_targets;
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
mod text_walk;
mod trait_method_slots;
mod transfer;
mod try_flows;
mod type_path;
mod user_function;
mod value_parts;
mod walk_context;
mod written_bindings;

use call_results::CallResults;
use class_scope::ClassScope;
use escaping_parameters::EscapingParameters;
use flow_graph::FlowGraph;
use reached_classes::ReachedClasses;
use refusal_sites::RefusalSites;
use representation::Representation;
use slot_classes::SlotClasses;
use slot_listing::SlotListing;
use text_decision_table::TextDecisionTable;
use text_facts::TextFacts;
use text_program::TextProgram;
use text_refusals::TextRefusals;
use text_report::TextReport;
pub use text_rewrite::TextRewrite;
use text_walk::TextWalk;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::source::SourceMap;
use crate::types::TypedProgram;

pub struct TextDecisions<'p> {
    program: TextProgram<'p>,
}

impl<'p> TextDecisions<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program: TextProgram::of(program),
        }
    }

    pub fn viewed_parameters(&self, lent: &FxHashSet<BindingId>) -> FxHashSet<BindingId> {
        let scope =
            |graph: &FlowGraph| ClassScope::Within(ReachedClasses::new(graph).deciding(lent));
        self.solved(scope, |solved| {
            let refusals = TextRefusals::new(solved.classes, solved.facts, solved.table);
            let refused = refusals.refused_parameters(solved.graph);
            let escaping = EscapingParameters::new(solved.graph).found(lent);
            (solved.listing.sections().iter())
                .flat_map(|section| &section.slots)
                .filter(|listed| {
                    listed
                        .slot
                        .parameter()
                        .is_some_and(|parameter| lent.contains(&parameter))
                })
                .filter(|listed| solved.table.of_slot(&listed.slot) == Representation::View)
                .filter_map(|listed| listed.slot.parameter())
                .filter(|parameter| !refused.contains(parameter) && !escaping.contains(parameter))
                .collect()
        })
    }

    pub fn report(&self, sources: &SourceMap) -> String {
        self.solved(
            |_| ClassScope::Whole,
            |solved| {
                let found = TextRefusals::new(solved.classes, solved.facts, solved.table).found();
                let refusals = RefusalSites::new(solved.classes, solved.facts).placed(found);
                TextReport::new(&self.program, solved.table, &refusals)
                    .written(solved.listing, sources)
            },
        )
    }

    fn solved<R>(
        &self,
        scope: impl FnOnce(&FlowGraph) -> ClassScope,
        read: impl FnOnce(&SolvedText<'_, '_>) -> R,
    ) -> R {
        let (graph, listing) = TextWalk::of(&self.program);
        let classes = SlotClasses::new(&graph, scope(&graph));
        let calls = CallResults::of(&graph, &classes);
        let facts = TextFacts::spread(&classes, &calls);
        let table = TextDecisionTable::decide(&graph, &classes, &facts);
        read(&SolvedText {
            graph: &graph,
            listing: &listing,
            classes: &classes,
            facts: &facts,
            table: &table,
        })
    }
}

struct SolvedText<'s, 'g> {
    graph: &'s FlowGraph,
    listing: &'s SlotListing,
    classes: &'s SlotClasses<'g>,
    facts: &'s TextFacts<'s, 'g>,
    table: &'s TextDecisionTable<'g>,
}
