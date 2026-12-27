mod argument_list;
mod argument_place;
mod argument_role;
mod argument_start;
mod assigned_in_place;
mod associated_item;
mod atomic_code;
mod body_names;
mod bound_before;
mod bound_literal;
mod bound_value;
mod box_call;
mod call_order;
mod called_templates;
mod callee_definitions;
mod cast_array;
mod closure_hold;
mod closure_holds;
mod closure_origin;
mod coerced_parameters;
mod constructed_types;
mod constructor_template;
mod converted_argument;
mod declared_callee;
mod declared_payloads;
mod declared_traits;
mod destructured_wrapper;
mod double_negation;
mod emitted_code;
mod emitted_node;
mod emitted_types;
mod emitted_value;
mod empty_let;
mod entry_point;
mod expected_types;
mod expression_statement;
mod expressions;
mod field_getter;
mod field_trait_items;
mod field_trait_path;
mod fixed_result_call;
mod form_scan;
mod format_arguments;
mod format_string;
mod fragment;
mod fresh_lifetimes;
mod function_borrow;
mod function_slot;
mod function_slot_search;
mod function_sources;
mod generic_callees;
mod generic_constructors;
mod generic_function_local;
mod generic_positions;
mod global_paths;
mod held_arguments;
mod held_closures;
mod held_types;
mod helper_generics;
mod hidden_parts;
mod identifier;
mod indented_source;
mod indexed_element;
mod inlined_lambda;
mod item_info;
mod item_kind;
mod item_lifetimes;
mod item_order;
mod item_visibilities;
mod items;
mod lender_lifetimes;
mod lent_locals;
mod lent_temporaries;
mod let_annotation;
mod let_binder;
mod let_statement;
mod lift_placement;
mod lifted_statement_writer;
mod lifted_temporary;
mod lifted_value;
mod literal;
mod literal_generics;
mod local_holds;
mod locals;
mod macro_call;
mod main_body_name;
mod main_start;
mod map_update_block;
mod matches_call;
mod member;
mod memo;
mod module_declarations;
mod module_index;
mod module_items;
mod module_name;
mod module_tree;
mod nested_function;
mod nested_generics;
mod nesting;
mod number_literal;
mod open_calls;
mod open_delimiter;
mod open_literals;
mod operator;
mod outer_reference;
mod outer_references;
mod panic_hook;
mod panic_kinds;
mod panic_locations;
mod panic_range;
mod panic_span_encoding;
mod panic_span_table;
mod parameter_lifetimes;
mod parameter_showings;
mod part_reach;
mod pattern_emission;
mod pattern_parts;
mod pattern_place;
mod pattern_shape;
mod pinned_constructor;
mod plan;
mod planned_definitions;
mod planned_items;
mod preceded_code;
mod prefixed_code;
mod print_formats;
mod problems;
mod prologue;
mod receiver_role;
mod result_capture;
mod result_parameters;
mod runtime;
mod runtime_callee;
mod runtime_function;
mod runtime_part;
mod runtime_signature;
mod runtime_source;
mod runtime_supertraits;
mod rust_fallback;
mod rust_positions;
mod rust_prelude_methods;
mod rust_template_local;
mod scanned_part;
mod shared_functions;
mod short_form;
mod signature_parts;
mod slice_coercions;
mod slice_place;
mod slot_arena;
mod slot_calls;
mod slot_entry;
mod slot_flows;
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
mod template_error;
mod template_problems;
#[cfg(test)]
mod test_program;
mod tied_let;
mod tied_let_writer;
mod tied_signature;
mod tied_signature_builder;
mod trait_call;
mod trait_method;
mod trait_paths;
mod trait_receiver;
mod trait_scope;
mod trait_scopes;
mod trait_use_search;
mod tree_position;
mod try_scope;
mod type_anchor;
mod type_arguments;
mod type_cast;
mod type_context;
mod type_parameters;
mod type_position;
mod types;
mod unlent_parameters;
mod unnamed_closures;
mod unnamed_type;
mod unsized_parameters;
mod untied_borrows;
mod untyped_entries;
mod update_argument;
mod visibility;
mod wrapped_call;
mod writer;
mod written_callee;
mod written_closures;
mod written_generics;
mod written_sites;
mod written_type_call;
mod written_value;

pub use runtime::RuntimeModule;
pub use rust_prelude_methods::RustPreludeMethods;
pub use writer::SpanMap;

use crate::diagnostic::Diagnostics;
use crate::ownership::ReachSearch;
use crate::source::{SourceMap, Span};
use crate::types::{DefinitionTable, Destructors, ProgramReach, TypedProgram};
use emitted_types::EmittedTypes;
use generic_constructors::GenericConstructors;
use items::ItemEmitter;
use panic_hook::PanicHook;
use panic_span_table::PanicSpanTable;
use plan::EmitPlan;
use problems::EmitProblems;
use unsized_parameters::UnsizedParameters;
use writer::RustWriter;

pub struct EmittedCrate {
    pub code: String,
    pub span_map: SpanMap,
    pub names: Vec<(String, String)>,
    pub emission: EmissionWork,
    pub formatting: Option<FormattingWork>,
}

impl EmittedCrate {
    #[inline(never)]
    pub fn with_panic_report(mut self, sources: &SourceMap) -> Self {
        let table = PanicSpanTable::new(&self.code, sources).line_of(&self.span_map);
        PanicHook::write_at_the_end_of_the_runtime(&mut self.code);
        self.code.push_str(&table);
        self
    }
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
        Self::emit_reached(program, &program.ownership.reach)
    }

    #[inline(never)]
    pub fn emit_library(program: &TypedProgram) -> Result<EmittedCrate, Diagnostics> {
        let definitions = DefinitionTable::of(program);
        let reach = ReachSearch::of_project_definitions(program, &definitions);
        Self::emit_reached(program, &reach)
    }

    fn emit_reached(
        program: &TypedProgram,
        reach: &ProgramReach,
    ) -> Result<EmittedCrate, Diagnostics> {
        let mut generic = Vec::new();
        loop {
            let definitions = DefinitionTable::of(program).with_replaced(&generic);
            let plan = EmitPlan::build(program, reach, definitions)?;
            let needed = GenericConstructors::needed_by(program, &plan);
            if needed.is_empty() {
                return Self::emit_planned(program, &plan);
            }
            drop(plan);
            generic.extend(needed);
        }
    }

    fn emit_planned(program: &TypedProgram, plan: &EmitPlan) -> Result<EmittedCrate, Diagnostics> {
        let unsized_parameters = UnsizedParameters::of(program, plan);
        let destroyed = Destructors::new(program.declarations.traits()).types();
        let types = EmittedTypes::new(
            program.declarations.types(),
            &unsized_parameters,
            &destroyed,
        );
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
