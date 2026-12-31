mod access;
mod admissible;
mod admissible_types;
mod argument_adoption;
mod argument_context;
mod associated;
mod assumed_collections;
mod body_scope;
mod borrow_rules;
mod borrowed_items;
mod borrowed_items_sources;
mod bound_links;
mod bound_search;
mod bounds;
mod boxed_object_bounds;
mod callee_borrows;
mod changed_operand;
mod check_round;
mod checked_program;
mod checked_program_assembly;
mod checked_program_owners;
mod checker;
mod checking_facts;
mod chooser_bounds;
mod clause_check;
mod clause_choice;
mod clone_rules;
mod closure_carriage;
pub mod closures;
mod collected_facts;
#[cfg(test)]
mod collected_program_fixture;
mod collection;
mod collection_assumption;
mod collection_call;
mod collection_call_selection;
mod collection_item;
mod collection_kind;
mod component;
pub mod constants;
mod copy;
mod copy_requirement;
mod declarations;
mod deferred_borrows;
mod deferred_decisions;
mod definition_facts;
mod definition_kind;
mod definition_order;
mod definition_outcomes;
mod definition_records;
mod definition_signatures;
mod destructor_check;
mod destructors;
mod discharge_context;
mod discharge_rechecks;
mod enclosing_definition;
mod endless_instantiation;
mod entry_success;
mod enum_trait_help;
mod error_explanation;
mod error_reach;
mod error_sites;
mod escaping_borrow;
mod examined_bounds;
mod expectation;
mod expected_borrow;
mod expected_call;
mod explanation_sources;
mod field_copies;
mod fields;
mod finalize;
mod finalizer_sources;
mod finalizer_state;
mod first_positions;
mod fixed_types;
mod form_selection;
mod forms;
mod function_frame;
mod function_shape;
mod function_uses;
mod generalization;
mod generalized_parameters;
mod given_holders;
mod global_types;
mod group_depths;
mod group_recording;
mod held_binders;
mod held_view_borrow;
mod implementation_check;
mod implementation_collector;
mod implementation_verdict;
mod implementor_list;
mod impls;
mod index_checks;
mod inferred_at;
mod inferred_read;
mod inferred_span;
mod inferred_text;
mod inherited_refusals;
mod inherited_rules;
mod inline_schemes;
mod inline_templates;
mod instantiation;
mod instantiation_target;
mod key_borrow;
mod labeled_fields;
mod link_sources;
mod literal_defaults;
mod literal_kind;
mod literal_parameters;
mod literal_primitives;
pub mod literal_ranges;
mod literal_state;
mod locals;
mod lowered_associated_value;
mod lowered_binders;
mod lowered_impl;
mod macros;
mod map_type;
mod meetable_bounds;
mod method_receivers;
mod method_signature;
mod missing_annotations;
mod missing_read;
mod mode_demands;
mod mode_walk;
mod named_functions;
mod negative_index_literals;
mod obligation_discharge;
mod obligations;
mod opaque_positions;
mod open_annotations;
mod open_call;
mod open_collections;
mod open_item_site;
mod open_read;
mod open_read_facts;
mod open_read_settlement;
mod open_reports;
mod open_round_end;
mod open_type;
mod open_write;
mod owner_uses;
pub mod owners;
mod parameter_borrows;
mod parameter_call;
mod passing;
mod path_trait_rules;
mod patterns;
mod pending;
mod pending_borrow_decision;
mod pinnable_variables;
mod pinned_owners;
mod pinning;
mod placeholder_site;
mod position_tie;
mod positional_read;
mod problems;
mod program;
mod program_end_checks;
mod program_end_sources;
mod program_type;
mod projection;
mod projection_check;
mod projection_facts;
mod projections_builder;
mod reached_traits;
mod reaching_read;
mod reaching_read_set;
mod reaching_reads;
mod reaching_structs;
mod read_kind;
mod read_settlements;
mod reader_shape;
mod receiver_kind;
mod recur_target;
mod recursive_try_warning;
mod reference_depth;
mod refusal_wording;
mod refused_read;
mod regions;
mod registered_template;
mod reopened_position;
mod reopened_positions;
mod reports;
mod result_borrow_source;
mod result_regions;
mod result_span;
mod returned_call;
mod returned_let;
mod round_errors;
mod row_settlement;
mod runs;
mod rust_definition;
mod rust_leaf;
mod rust_scheme_assignment;
mod rust_scheme_context;
mod rust_types;
mod scheme_environment;
mod scheme_lowering;
mod schemes;
mod selfless_method;
mod selfless_methods;
mod settled_read;
mod settlement;
mod shared_definitions;
mod shown_read_mismatch;
mod signature_names;
mod signature_owner;
mod signature_scheme;
mod stored_flows;
mod string_view_calls;
mod string_views;
mod struct_trait_help;
mod structural;
mod structural_use_records;
mod structural_uses;
mod synthetic_signature;
mod synthetic_template;
mod template_author;
mod template_clauses;
mod template_signature;
mod template_ties;
mod templates;
mod text_place;
mod text_viewing;
mod text_views;
mod tied_positions;
mod trait_arguments;
mod trait_claim_check;
mod traits;
mod try_conversion;
mod try_source;
mod try_target;
mod ty;
mod type_slot;
mod type_slots;
mod type_text_writer;
mod typed;
mod typing_records;
mod unheld_at;
mod unheld_binder;
mod unification;
mod unproven_bound_sources;
mod unsettled_reads;
mod unsized_arguments;
mod vector_modes;
mod vector_parameters;
mod view_coercion;
mod written_argument;
mod written_derive;
mod written_parameters;
mod written_projection;
mod written_refusal;
mod written_signatures;
mod written_type_facts;
#[cfg(test)]
mod written_type_fixture;
mod written_type_lowering;
mod written_type_owners;
mod written_type_records;
mod written_type_variables;

pub use crate::core::ClosureKind;
pub use bounds::BoundOrigins;
pub use clause_choice::ClauseChoice;
pub use clone_rules::CloneRules;
pub use closures::{
    CaptureMode, ClosureAnnotations, ClosureFacts, ClosureForms, RecordedClosures, TiedClosure,
};
pub use collection::Collection;
pub use collection_kind::CollectionKind;
pub use copy::{CopyRules, InferredCopies};
pub use declarations::{
    BoxedPayload, Declarations, DeclaredHolders, DeclaredParts, DeclaredTypes, EnumCases,
    EnumDefinition, EnumTable, MutBorrows, PayloadPosition, RestoredGeneric, SharingHolders,
    StoringConstructor, StructDefinition, StructTable, TraitDeclarations, TypeDeclarations,
    UnderlyingStruct, VariantDefinition, VariantPayload,
};
pub use destructors::Destructors;
pub use endless_instantiation::EndlessInstantiationCheck;
pub use field_copies::{FieldCopies, JudgedDefinitions, PlacedCopies, PlacedCopy};
pub use fields::{
    AccessPath, AccessStep, FieldGetterName, FieldOrder, FieldPlace, FieldReadSettlement,
    FieldTraitPlan, FieldTraits, WrittenRoot,
};
pub use generalization::MentionedGenerics;
pub use held_view_borrow::{HeldViewBorrow, PassedReference};
pub use impls::{ImplPosition, ImplSelection};
pub use inherited_rules::InheritedRules;
pub use inline_schemes::{DroppedInlineSchemes, InlineSchemes, KeptInlineSchemes};
pub use literal_primitives::LiteralPrimitives;
pub use map_type::MapType;
pub use mode_demands::ModeDemands;
pub use mode_walk::ModeWalk;
pub use named_functions::{FunctionValueWrapper, NamedFunction, WrappedFunction};
pub use obligations::Implementor;
pub use parameter_borrows::ParameterBorrows;
pub use passing::{
    ArgumentChange, ArgumentUsage, ExtraLayers, ParamMode, ParameterCopy, ParameterModes,
    ParameterRole, Parameterized, PassedCall, PassedCallMut, ReadUsage, StoredLenders,
};
pub use patterns::PatternPartTypes;
pub use pinning::{InstantiationReport, Pinning, UndecidedGenerics, UnreachedBodies};
pub use position_tie::PositionTie;
pub use program::{
    CalledFunction, DefinitionEntry, DefinitionGraph, DefinitionLookup, DefinitionTable,
    FormResult, FormResults, MacroCodeGraph, MainResult, ParameterBounds, PreludeBindings,
    ProgramDefinitions, ProgramReach,
};
pub use projection::{AssociatedType, ProjectionTable};
pub use read_kind::ReadKind;
pub use receiver_kind::ReceiverKind;
pub use regions::{MethodLifetimes, Regions, TraitMethodLifetimes};
pub use result_regions::ResultRegions;
pub use runs::{BodyFailures, CheckRun, CheckedRun, LearnedFacts, RefusedRun, RunRules};
pub use rust_leaf::{RustLeaf, TemplateLeaf};
pub use rust_types::{
    BorrowingTypes, OpaqueTypes, Pipelines, RustDefinedTypes, RustType, RustTypeTable,
};
pub use stored_flows::StoredFlows;
pub use structural_uses::{StructuralUse, StructuralUses};
pub use synthetic_template::{SyntheticTemplate, TemplateRead};
pub use template_ties::TemplateTies;
pub use templates::{TemplateBorrows, TemplateName};
pub use text_views::{TextViewRow, TextViews};
pub use traits::{
    CandidateAnswer, GenericAnswer, InferableDerives, LoweredRows, OpenAnswer, RustTrait,
    StructuralTrait, TraitMethodInfo, TraitTable,
};
pub use ty::{
    Bound, GenericBinding, GenericId, GenericParam, Lifetime, LifetimeTies, NameDisplay,
    PastedType, Scheme, SchemeBindings, SpelledApart, SuggestedType, TextSpelling, Type,
    TypeDisplay, TypeLifetimes, TypePaster, TypeVar, Unborrowed,
};
pub use typed::{
    Borrow, BorrowedIndex, ChangedRoot, CheckedParameters, ClosureType, CopiedOut, FunctionCopy,
    HeldGenerics, LentPlaces, OwnedPlace, OwnershipFacts, PendingModeCheck, ReturnedFrom,
    ReturnedValues, SingleInstantiations, SoughtLocals, TailCalls, TailRecurrence,
    TryErrorConversion, TypedArgument, TypedArm, TypedAssignment, TypedAssociatedType, TypedBinder,
    TypedBlock, TypedBodyItem, TypedControl, TypedConversion, TypedDefinition, TypedExpr,
    TypedExprKind, TypedImplMethod, TypedLambda, TypedLeaf, TypedMatch, TypedModule, TypedPattern,
    TypedPatternKind, TypedProgram, TypedStructExpr, TypedTrait, TypedTraitImpl, TypedTraitMethod,
    WholeWrite, WrittenBorrows,
};
pub use view_coercion::ViewCoercion;
