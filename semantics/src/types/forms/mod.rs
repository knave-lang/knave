mod application;
mod argument_list;
#[cfg(test)]
mod argument_list_fixture;
mod association;
mod body;
#[cfg(test)]
mod body_fixture;
mod borrowing;
mod capabilities;
#[cfg(test)]
mod closure_fixture;
mod closure_literal;
#[cfg(test)]
pub(in crate::types) mod collection_fixtures;
mod collection_iteration;
mod conditional;
mod copied_items;
mod copied_option;
mod dereference;
mod entered_field;
mod expected_child;
mod expected_function;
mod expression_form;
mod field_access;
#[cfg(test)]
mod field_fixture;
mod field_step;
#[cfg(test)]
mod form_fixtures;
mod function_value_wrapping;
mod if_operands;
mod inline_rust;
mod iterated_argument;
#[cfg(test)]
mod iteration_fixture;
mod key_borrow_check;
mod key_match;
mod key_match_trial;
mod labeled_variant_construction;
mod literal_value;
mod local_binding;
mod map_iteration;
mod map_key_rules;
mod map_lookup;
mod map_update;
#[cfg(test)]
mod match_fixture;
mod matched_text;
mod open_query_types;
mod open_set_at;
mod pair_part_read;
mod passed_argument;
mod passed_query;
mod path_walk;
mod path_write;
mod pattern_match;
mod place_type;
mod place_write;
mod propagation;
mod recurrence;
mod sequence;
mod slice_get;
mod slice_iteration;
mod string_push;
mod struct_construction;
mod struct_fields;
#[cfg(test)]
mod struct_fixture;
mod struct_update;
mod synthetic_call;
mod type_text_request;
mod updated_owner;
mod variable_reference;
mod variant_construction;
mod vector_push;
mod walked_key;
mod walked_path;
mod whole_place_write;
mod write_collection;

pub(super) use application::Application;
pub(super) use association::Association;
use body::Body;
pub(super) use borrowing::Borrowing;
pub(super) use capabilities::{
    AnnotationLowering, ArgumentPassings, Bindings, BorrowedItemsExplanations, BorrowedStringViews,
    BoxCoercion, BoxedTypes, CalleeFunctions, CalleeParameterFacts, CalleePassings, CalleeTexts,
    ChangedArguments, ChildTyping, ClosureResultViewing, CollectionAssumptions,
    CollectionCallTyping, CollectionLookups, CopyDemands, CopyOnlyUnknowns, CopyTypes, CopyValues,
    DeclaredFieldReads, DeferredCallChecks, DeferredKeyBorrows, ExpectedBorrows,
    ExpectedChildTyping, FieldMoves, FieldOwnerTyping, FieldReadSources, FunctionCopying,
    FunctionFrames, FunctionValueWrappers, GlobalReferences, IteratorItems, IteratorShapes,
    LiteralChecks, LiteralDefaultNotes, LiteralKinds, LiteralParameterDefaults, LiteralUnknowns,
    LocalScope, LocalTypes, MacroFieldReads, MacroOriginLookups, MapKeyTraits, MatchJudging,
    MissingTraitReports, Obligations, OpenUnknowns, OpenWrites, OperandTyping, OptionShapes,
    PairParts, PairShapes, ParameterSharing, PastedTypes, PatternLowering, PlaceReads,
    PlainTypeDisplays, PrivateFields, ProgramRustTypeLookups, RecurTargets, RecursiveTryWarnings,
    ReferenceLayers, ReferentCollections, ReportedErrors, SchemeInstantiation, ShallowResolution,
    SharedPassingRules, SliceShapes, SmallCopies, StringViewRules, StructBases, StructDeclarations,
    TemplateSchemes, TextViewing, TraitSatisfaction, TryConversions, TrySources, TryTargets,
    TypeArguments, TypeCoercions, TypeDisplays, TypeFitting, TypeTextRecords, TypeUnification,
    UnificationTrials, UnknownResolution, Unknowns, UpdateBounds, VariantArms, VariantOwners,
    VariantSites, VectorBases, VectorShapes,
};
use capabilities::{
    ArgumentListTyping, ArgumentTyping, AssociationTyping, BodyTyping, ClosureArguments,
    CollectionItemLookups, CollectionItems, CollectionIterationTyping, CopiedOptionTyping,
    CopiedOptions, FieldAccessTyping, FieldStepTyping, FieldSteps, FunctionValues,
    IteratedArgumentTyping, IteratedArguments, KeyBorrows, MapIterationTyping, MapKeys,
    MapLookupTyping, OpenSetAtSelection, OpenSetAtTyping, PairPartTyping, PathWalkTyping,
    PathWalks, PathWriteTyping, PlaceWrites, SliceGetTyping, SliceIterationTyping,
    StringPushTyping, StructConstructionTyping, StructUpdateTyping, SyntheticCallSteps,
    VariableTyping, VectorPushTyping, WholePlaceWriteTyping, WriteCollectionTyping,
};
pub(super) use closure_literal::ClosureLiteral;
pub(super) use collection_iteration::CollectionIteration;
pub(super) use conditional::Conditional;
use copied_items::CopiedItems;
pub(super) use dereference::Dereference;
use entered_field::EnteredField;
pub(super) use expected_child::ExpectedChild;
pub(super) use expected_function::ExpectedFunction;
pub(super) use expression_form::ExpressionForm;
pub(super) use field_access::FieldAccess;
pub(super) use if_operands::IfOperands;
pub(super) use inline_rust::InlineRust;
pub(super) use key_borrow_check::KeyBorrowCheck;
pub(super) use labeled_variant_construction::LabeledVariantConstruction;
pub(super) use literal_value::LiteralValue;
pub(super) use map_iteration::MapIteration;
pub(super) use map_key_rules::MapKeyRules;
pub(super) use map_lookup::MapLookup;
pub(super) use map_update::MapUpdate;
use matched_text::MatchedText;
pub(super) use open_set_at::OpenSetAt;
pub(super) use pair_part_read::PairPartRead;
pub(super) use path_write::PathWrite;
pub(super) use pattern_match::PatternMatch;
use place_type::PlaceType;
pub(super) use propagation::Propagation;
pub(super) use recurrence::Recurrence;
pub(super) use sequence::Sequence;
pub(super) use slice_get::SliceGet;
use slice_iteration::SliceIteration;
pub(super) use string_push::StringPush;
pub(super) use struct_construction::StructConstruction;
pub(super) use struct_update::StructUpdate;
use synthetic_call::{SyntheticCall, SyntheticCalls};
pub(super) use type_text_request::TypeTextRequest;
pub(super) use variable_reference::VariableReference;
pub(super) use variant_construction::VariantConstruction;
pub(super) use vector_push::VectorPush;
use walked_path::WalkedPath;
pub(super) use whole_place_write::WholePlaceWrite;
pub(super) use write_collection::WriteCollection;
