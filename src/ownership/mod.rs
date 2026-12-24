mod aliased_changes;
mod aliases;
mod assigned_place;
mod binding_closures;
mod borrowing_lambdas;
mod bound_closure_kinds;
mod bound_field_moves;
mod bound_locals;
mod bound_part;
mod call_result_sources;
mod call_ties;
mod callee_parameters;
mod callers;
mod captured_extent;
mod captured_move;
mod captured_part;
mod captured_reads;
mod captured_use;
mod captured_use_problems;
mod changed_locals;
mod changed_places;
mod changes;
mod checks;
mod closure_arguments;
mod closure_marks;
mod closure_passes;
mod closure_results;
mod closure_sinking;
mod closure_value;
mod constant_values;
mod copied_parameters;
mod copied_reads;
mod deferred_closure_locals;
mod deferred_temporaries;
mod definitions;
mod destroyed_holder;
mod destroyed_holders;
mod destructor_move;
mod destructor_move_problems;
mod destructor_moves;
mod destructor_rules;
mod dropped_value;
mod dropped_value_problems;
mod escaping_lambdas;
mod every_borrow_kept;
mod field_read_use;
mod found_move;
mod function_value;
mod function_values;
mod functions;
mod gate;
mod held;
mod held_view_arguments;
mod helper_closure;
mod helper_closures;
mod helper_kinds;
mod helper_value;
mod inferred_modes;
mod kept_borrows;
mod kept_by_result;
mod kept_call;
mod kept_temporaries;
mod kept_temporary_problems;
mod kind_map;
mod kind_maps;
mod kind_sources;
mod kinds;
mod known_kinds;
mod lambda_address;
mod lambda_nesting;
mod lambda_parameters;
#[cfg(test)]
mod lambda_source;
mod later_change_reads;
mod lent_borrows;
mod lent_temporary;
mod lent_text;
mod lent_text_origin;
mod loans;
mod local_borrows;
mod map_field;
mod marked_lambda_walk;
mod matched_place;
mod method_definitions;
mod modes;
mod move_causes;
mod move_problem;
mod move_reconciliation;
mod move_report;
mod moved_capture;
mod moved_captures;
mod moved_definition_problems;
mod moved_place;
mod moved_use;
mod moved_use_help;
mod moved_value_problems;
mod moved_values;
mod moves;
mod moving_read;
mod mutable_reference_passing;
mod mutation;
mod named_callee;
mod names;
mod needs_ownership_problems;
mod one_lifetime_structs;
mod operand_types;
mod outer_captures;
mod owned_bindings;
mod owned_closures;
mod owned_functions;
mod owned_next_values;
mod owned_parameters;
mod owned_values;
mod ownership_cause;
mod owning_parameter;
mod owning_parameter_problems;
mod owning_parameters;
mod parameter_adjustments;
mod parameter_owner;
mod parameter_uses;
mod part_borrow;
mod part_labels;
mod part_move_reports;
mod part_types;
mod pending_diagnostic;
mod place_arguments;
mod place_origins;
mod place_read;
mod place_text;
mod possible_copies;
mod postponed_errors;
mod problems;
mod program_tables;
mod promoted_constants;
mod promoted_definitions;
mod promoted_divisions;
mod reach_search;
mod reachable_changes;
mod read_usage;
mod reassigned_lenders;
mod reference_param_at_value;
mod refusals;
mod regions;
mod repeats;
mod result_captures;
mod result_scope;
mod result_source;
mod result_ties;
mod returned;
mod returned_closure_uses;
mod returned_closures;
mod returned_lambdas;
mod returning;
mod rewrite;
mod shrinkable_functions;
mod shrunk_parameters;
mod signature_ties;
mod signatures;
mod slices;
mod slots;
mod stored;
mod stored_definitions;
mod stored_lending;
mod struct_borrow_walk;
mod struct_borrows;
mod subtree;
mod sunk_closures;
mod taken_fields;
mod taken_parts;
mod taken_whole;
mod text;
mod tied_parts;
mod trait_slices;
mod typed_part;
mod uncoerced_parameters;
mod undivided_value;
mod undivided_values;
mod update_bases;
mod update_fix;
mod update_move;
mod update_moves;
mod update_order;
mod updated_value;
mod usage;
mod value_flows;
mod value_kinds;
mod values;
mod verdict;
mod view_passing;
mod whole_value_changes;
mod worklist;
mod written_functions;
mod written_update;
mod written_updates;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingArena, BindingId};
use crate::diagnostic::{DiagnosticCode, Diagnostics};
use crate::types::owners::BuiltParts;
use crate::types::{
    CopyRules, DefinitionTable, Destructors, InferredCopies, ParameterModes, PendingModeCheck,
    Pipelines, ProgramDefinitions, TypedDefinition, TypedExprKind, TypedProgram,
};
use aliased_changes::AliasedChanges;
use borrowing_lambdas::BorrowingLambdas;
use callee_parameters::CalleeParameters;
use checks::OwnershipNeeds;
use closure_arguments::ClosureArguments;
use closure_marks::ClosureMarks;
use closure_results::ClosureResults;
use copied_parameters::CopiedParameters;
use copied_reads::CopiedMutReads;
use deferred_temporaries::DeferredTemporaries;
use destructor_moves::DestructorMoves;
use escaping_lambdas::EscapingLambdas;
use functions::{FunctionTable, ParamMode};
use held_view_arguments::HeldViewArguments;
use kept_temporaries::KeptTemporaries;
use kind_sources::KindSources;
use kinds::{ClosureKinds, KindReport};
use modes::ModeInference;
use move_causes::MoveCauses;
use move_reconciliation::MoveReconciliation;
use move_report::MoveReport;
use moves::MoveChecker;
use names::ChangingFunctionNames;
use owned_functions::OwnedFunctions;
use owning_parameters::OwningParameters;
use place_arguments::PlaceArguments;
use problems::OwnershipProblems;
use program_tables::ProgramTables;
use returned::ReturnedBorrows;
use returned_closure_uses::ReturnedClosureUses;
use returned_closures::ReturnedClosures;
use rewrite::ModeRewrite;
use slices::ShrinkSelection;
use stored::StoredClosures;
use stored_definitions::StoredDefinitions;
use stored_lending::StoredLending;
use sunk_closures::SunkClosures;
use uncoerced_parameters::UncoercedMethodParameters;
use undivided_values::UndividedValues;
use values::FunctionValueModes;

pub use changed_locals::ChangedLocals;
pub use changes::InPlaceChanges;
pub use gate::{EnforcedOwnership, OwnershipGate, TextReportOwnership, WaivedOwnership};
pub use loans::{LabeledSpans, LoanConflicts, LoanFacts};
pub use mutation::ChangedValues;
pub use part_move_reports::PartMoveReports;
pub use postponed_errors::PostponedErrors;
pub use reach_search::ReachSearch;
use regions::RegionRecord;
pub use signatures::{
    MethodElisions, MethodLifetimes, MethodSignature, OpaqueBorrows, SharedLifetimes,
    TraitMethodElisions,
};
pub use text::TextDecisions;
use text::TextRewrite;
pub use update_order::StructUpdateOrder;
pub use verdict::OwnershipVerdict;

pub struct OwnershipChecker;

struct OwnershipFindings {
    inferred_copies: InferredCopies,
    refusals: Diagnostics,
    postponed: Diagnostics,
    part_moves: PartMoveReports,
    warnings: Diagnostics,
}

impl OwnershipFindings {
    fn enforced(mut self, program: &mut TypedProgram) -> Result<OwnershipVerdict, Diagnostics> {
        if self.refusals.has_errors() {
            self.refusals.extend(self.postponed);
            self.refusals.extend(self.part_moves.into_decided());
            self.refusals.extend(self.warnings);
            return Err(self.refusals);
        }
        program.warnings.extend(self.warnings);
        Ok(OwnershipVerdict {
            inferred_copies: self.inferred_copies,
            postponed: self.postponed,
            part_moves: self.part_moves,
        })
    }

    fn waived(self, program: &mut TypedProgram) -> InferredCopies {
        program.warnings.extend(self.warnings);
        self.inferred_copies
    }
}

impl OwnershipChecker {
    pub fn check(program: &mut TypedProgram) -> Result<OwnershipVerdict, Diagnostics> {
        Self::findings(program).enforced(program)
    }

    pub fn waived(program: &mut TypedProgram) -> InferredCopies {
        Self::findings(program).waived(program)
    }

    pub fn record_regions(program: &mut TypedProgram) {
        let definitions = DefinitionTable::of(program);
        let reaches = ReachSearch::of_main_and_user_definitions(program, &definitions);
        let regions = RegionRecord::of(program, &definitions, &reaches.from_user_definitions);
        program.ownership.reach = reaches.main;
        program.ownership.regions = regions;
    }

    fn findings(program: &mut TypedProgram) -> OwnershipFindings {
        let functions = FunctionTable::collect(program);
        let copied = CopiedParameters::of(&program.ownership.field_copies.placed);
        let inferred = ModeInference::new(
            &functions,
            CopyRules::new(&program.declarations, &program.generics),
            &copied,
        )
        .run();
        let modes = inferred.modes();
        program.ownership.parameter_modes = ParameterModes::new(modes.clone());
        let mut diagnostics = Diagnostics::default();
        Self::check_written_modes(
            &program.pending_mode_checks,
            &functions,
            modes,
            &program.bindings,
            &mut diagnostics,
        );
        let slices = ShrinkSelection::of(program, &functions, modes)
            .map(|selection| selection.run())
            .unwrap_or_default();
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let mut rewrite = ModeRewrite::new(
            &functions,
            modes,
            slices.parameters(),
            &copy,
            UncoercedMethodParameters::of(program),
        );
        let copied_reads = CopiedMutReads::new(&functions, modes, &copy);
        rewrite.apply(program);
        copied_reads.apply(program, rewrite.function_params());
        if rewrite.views().passed_any() {
            HeldViewArguments::of(program, &functions, &rewrite).borrow_in(program);
        }
        let copy = CopyRules::new(&program.declarations, &program.generics);
        diagnostics.extend(
            PlaceArguments::new(program, &functions, rewrite.function_params(), &copy).check(),
        );
        diagnostics.extend(AliasedChanges::new(program, rewrite.function_params()).check());
        diagnostics.extend(ReturnedClosureUses::new(program, &copy).check());
        slices.rewrite_declarations(program);
        let text = TextRewrite::of(program);
        text.apply(program);
        let viewed_modes = text.viewed_parameter_modes(program, rewrite.function_params());
        FunctionValueModes::apply(program, &viewed_modes, &copied_reads)
            .into_iter()
            .for_each(|diagnostic| diagnostics.push(diagnostic));
        StoredClosures::check(program)
            .into_iter()
            .for_each(|diagnostic| diagnostics.push(diagnostic));
        let destroyed = Destructors::new(program.declarations.traits()).types();
        Self::sink_then_mark_closures(program, &destroyed);
        program.ownership.escaping_lambdas = EscapingLambdas::in_program(program);
        program.ownership.borrowing_lambdas = BorrowingLambdas::in_program(program);
        let mut modules = std::mem::take(&mut program.modules);
        let kinds = ClosureKinds::new(KindSources::of(program, &modules));
        let report = kinds.run(&mut modules, &program.ownership.field_copies);
        program.modules = modules;
        Self::apply_kinds(program, report, &mut diagnostics);
        program.ownership.stored_lenders = StoredLending::of(program);
        let mut inferred_copies = InferredCopies::default();
        let mut part_moves = PartMoveReports::default();
        let pipelines = Pipelines::new(program.declarations.types().rust_types());
        let stored_definitions = StoredDefinitions::of(program);
        let definitions = DefinitionTable::of(program);
        let results = ClosureResults::new(program, &definitions);
        let undivided = UndividedValues::new(program.declarations.types(), &destroyed);
        let returned_borrows = ReturnedBorrows::new(program);
        let owned_functions = OwnedFunctions::except(&program.ownership.stored_function_parameters);
        let owners = OwningParameters::new(program, &functions, &inferred);
        let reconciliation = MoveReconciliation::new(
            MoveCauses::new(program, &owners),
            DestructorMoves::among(program, &destroyed),
        );
        let callees = CalleeParameters {
            types: rewrite.function_params(),
            owners: &owners,
        };
        let move_report = |definition: &TypedDefinition| match &definition.value.kind {
            TypedExprKind::Fn(lambda) => MoveChecker::new(&stored_definitions, results, &undivided)
                .owning_functions(owned_functions.passed_to(lambda))
                .check(definition.binding, lambda),
            _ if stored_definitions.contains(definition.binding) => {
                MoveChecker::new(&stored_definitions, results, &undivided)
                    .check_value(&definition.value)
            }
            _ => MoveReport::default(),
        };
        let replaced = program.ownership.field_copies.replaced().into_iter();
        for reader in replaced.filter_map(|reader| definitions.definition(reader)) {
            inferred_copies.extend(move_report(reader).inferred_copies);
        }
        for definition in ProgramDefinitions::new(program).judged() {
            returned_borrows
                .check_definition(definition)
                .into_iter()
                .for_each(|diagnostic| diagnostics.push(diagnostic));
            let report = move_report(definition);
            inferred_copies.extend(report.inferred_copies);
            let moves = reconciliation.of(&definition.value, report.problems);
            diagnostics.extend(moves.refusals);
            part_moves.extend(moves.part_moves);
            let needs = OwnershipNeeds::new(program, &callees, pipelines)
                .check(definition.binding, &definition.value);
            needs
                .into_iter()
                .for_each(|diagnostic| diagnostics.push(diagnostic));
        }
        Self::record_regions(program);
        LoanConflicts::of(program)
            .check(&LabeledSpans::of(&diagnostics))
            .into_iter()
            .for_each(|diagnostic| diagnostics.push(diagnostic));
        let definitions = DefinitionTable::of(program);
        let postponed = ClosureArguments::of(program, &definitions).check();
        let local_borrows = LabeledSpans::of_code(&diagnostics, &DiagnosticCode::LOCAL_BORROW);
        let parts = BuiltParts::new(program, &definitions);
        let tables = ProgramTables {
            program,
            definitions: &definitions,
            parts: &parts,
        };
        KeptTemporaries::new(tables, &local_borrows)
            .check()
            .into_iter()
            .for_each(|diagnostic| diagnostics.push(diagnostic));
        DeferredTemporaries::new(program)
            .check()
            .into_iter()
            .for_each(|diagnostic| diagnostics.push(diagnostic));
        OwnershipFindings {
            inferred_copies,
            refusals: diagnostics.distinct(),
            postponed: postponed.into_iter().collect::<Diagnostics>().distinct(),
            warnings: ChangingFunctionNames::check(program).distinct(),
            part_moves,
        }
    }

    fn sink_then_mark_closures(program: &mut TypedProgram, destroyed: &FxHashSet<BindingId>) {
        let mut returned = ReturnedClosures::in_program(program);
        while let Some(sunk) = SunkClosures::among(&returned, program, destroyed) {
            sunk.sink(program);
            returned = ReturnedClosures::in_program(program);
        }
        ClosureMarks::of(&returned, program).write(program);
    }

    fn apply_kinds(program: &mut TypedProgram, report: KindReport, diagnostics: &mut Diagnostics) {
        program.ownership.mutable_function_bindings = report.mutable_bindings;
        report
            .diagnostics
            .into_iter()
            .for_each(|diagnostic| diagnostics.push(diagnostic));
    }

    fn check_written_modes(
        checks: &[PendingModeCheck],
        functions: &FunctionTable,
        modes: &FxHashMap<BindingId, ParamMode>,
        bindings: &BindingArena,
        diagnostics: &mut Diagnostics,
    ) {
        for check in checks {
            let Some(info) = functions.get(check.callee) else {
                continue;
            };
            let Some(slot) = info.params.get(check.position) else {
                continue;
            };
            let mode = modes.get(&slot.binding).copied().unwrap_or(ParamMode::Own);
            if mode.accepts(check.kind) {
                continue;
            }
            diagnostics.push(OwnershipProblems::written_mode_mismatch(
                bindings.get(slot.binding).name(),
                check.kind,
                mode,
                check.span,
            ));
        }
    }
}
