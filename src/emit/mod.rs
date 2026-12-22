mod argument_role;
mod argument_start;
mod assigned_in_place;
mod bound_before;
mod bound_literal;
mod bound_value;
mod call_order;
mod call_slots;
mod called_templates;
mod callee_definitions;
mod callee_hold;
mod callee_slots;
mod closure_hold;
mod closure_holds;
mod coerced_parameters;
mod conflicting_arguments;
mod converted_argument;
mod declared_holders;
mod destructured_wrapper;
mod double_negation;
mod emitted_code;
mod emitted_types;
mod emitted_value;
mod entry_point;
mod expression_statement;
mod expressions;
mod field_getter;
mod field_trait_items;
mod field_trait_path;
mod fixed_result_call;
mod format_arguments;
mod format_string;
mod fragment;
mod fresh_lifetimes;
mod function_borrow;
mod function_pointers;
mod function_slot;
mod function_slot_search;
mod function_sources;
mod generic_callees;
mod generic_function_local;
mod generic_positions;
mod global_paths;
mod held_closures;
mod held_types;
mod holder_slots;
mod identifier;
mod inlined_lambda;
mod item_info;
mod item_kind;
mod item_lifetimes;
mod item_visibilities;
mod items;
mod lender_lifetimes;
mod lent_locals;
mod lent_temporaries;
mod let_annotation;
mod let_statement;
mod lift_placement;
mod lifted_statement_writer;
mod lifted_temporary;
mod lifted_value;
mod literal;
mod literal_generics;
mod local_closures;
mod local_holds;
mod local_slots;
mod locals;
mod macro_call;
mod map_update_block;
mod memo;
mod method_elisions;
mod module_declarations;
mod module_index;
mod module_items;
mod module_tree;
mod mutable_locals;
mod nesting;
mod number_literal;
mod opaque_borrows;
mod open_calls;
mod open_delimiter;
mod open_literals;
mod operator;
mod part_slots;
mod passed_closures;
mod passed_reference;
mod plan;
mod planned_definitions;
mod planned_items;
mod planned_program;
mod pointer_candidates;
mod pointer_signature;
mod preceded_code;
mod print_formats;
mod problems;
mod refused_pointers;
mod result_capture;
mod reused_locals;
mod runtime;
mod runtime_callee;
mod runtime_function;
mod runtime_part;
mod runtime_signature;
mod runtime_source;
mod runtime_traits;
mod rust_fallback;
mod scanned_part;
mod settled_pointers;
mod shared_functions;
mod short_form;
mod signature_borrows;
mod signature_positions;
mod slot_arena;
mod slot_entry;
mod slot_flows;
mod slot_search;
mod slot_shapes;
mod slot_signature;
mod slot_type;
mod slot_types;
mod slot_view;
mod stored_functions;
mod structural_impls;
mod substitution;
mod template;
mod template_arguments;
mod template_call_layouts;
#[cfg(test)]
mod test_program;
mod trait_use_search;
mod tree_position;
mod try_scope;
mod type_anchor;
mod type_context;
mod type_parts;
mod types;
mod unlent_parameters;
mod unnamed_closures;
mod unsized_parameters;
mod untied_borrows;
mod update_argument;
mod visibility;
mod writer;
mod written_callee;
mod written_closures;
mod written_sites;
mod written_type_call;
mod written_types;
mod written_value;

pub use runtime::RuntimeModule;
pub use writer::SpanMap;

use crate::diagnostic::Diagnostics;
use crate::ownership::ReachSearch;
use crate::source::Span;
use crate::types::{DefinitionTable, TypedProgram};
use emitted_types::EmittedTypes;
use items::ItemEmitter;
use plan::EmitPlan;
use problems::EmitProblems;
use settled_pointers::SettledPointers;
use unsized_parameters::UnsizedParameters;
use writer::RustWriter;

pub struct EmittedCrate {
    pub code: String,
    pub span_map: SpanMap,
    pub names: Vec<(String, String)>,
    pub emission: EmissionWork,
    pub formatting: Option<FormattingWork>,
}

#[derive(Clone, Copy, Default)]
pub struct EmissionWork {
    pub emitted_expressions: usize,
}

#[derive(Clone, Copy)]
pub struct FormattingWork {
    pub scanned_tokens: usize,
}

pub struct RustEmitter;

impl RustEmitter {
    #[inline(never)]
    pub fn emit(program: &TypedProgram, entry: Span) -> Result<EmittedCrate, Diagnostics> {
        if program.ownership.reach.main.is_none() {
            return Err(Diagnostics::from(EmitProblems::missing_main(entry)));
        }
        let definitions = DefinitionTable::of(program);
        let plan = EmitPlan::build(program, &program.ownership.reach, definitions)?;
        Self::emit_planned(program, &plan)
    }

    #[inline(never)]
    pub fn emit_library(program: &TypedProgram) -> Result<EmittedCrate, Diagnostics> {
        let definitions = DefinitionTable::of(program);
        let reach = ReachSearch::of_project_definitions(program, &definitions);
        Self::emit_planned(program, &EmitPlan::build(program, &reach, definitions)?)
    }

    fn emit_planned(program: &TypedProgram, plan: &EmitPlan) -> Result<EmittedCrate, Diagnostics> {
        let unsized_parameters = UnsizedParameters::of(program, plan);
        let pointers = SettledPointers::of(program, plan);
        let types = EmittedTypes::new(program.declarations.types(), &unsized_parameters, &pointers);
        let mut items = ItemEmitter::new(program, plan, types);
        let fragments = items.crate_fragments();
        let emission = items.emission();
        let mut problems = Diagnostics::default();
        items
            .problems
            .into_iter()
            .for_each(|problem| problems.push(problem));
        let mut writer = RustWriter::default();
        writer.write(&fragments);
        let (code, span_map) = writer.finish();
        let mut names = items.names;
        names.extend(
            plan.rust_names()
                .map(|(rust, user)| (rust.to_string(), user.to_string())),
        );
        problems.into_result(EmittedCrate {
            code,
            span_map,
            names,
            emission,
            formatting: None,
        })
    }
}
