mod access;
mod body_scope;
mod bounds;
mod checker;
pub mod closures;
mod collections;
pub mod constants;
mod declarations;
mod deferred_borrows;
mod deferred_decisions;
mod expectation;
mod expected_call;
mod facts;
mod field_copies;
mod fields;
mod form_selection;
mod forms;
mod function_frame;
mod function_shape;
mod inferred_span;
mod instantiation;
mod key_borrow;
mod labeled_fields;
pub mod literals;
mod locals;
mod obligations;
pub mod owners;
mod passing;
mod patterns;
mod problems;
mod program;
mod recur_target;
mod recursive_try_warning;
mod reopened_position;
mod reopened_positions;
mod result_span;
mod returned_call;
mod rounds;
mod rust_types;
mod schemes;
mod signatures;
mod templates;
mod traits;
mod try_conversion;
mod try_source;
mod try_target;
mod ty;
mod typed;
mod unification;
mod views;

pub use crate::core::ClosureKind;
pub use bounds::BoundOrigins;
pub use closures::{
    CaptureMode, ClosureAnnotations, ClosureFacts, ClosureForms, FunctionValueWrapper,
    NamedFunction, RecordedClosures, TiedClosure, WrappedFunction,
};
pub use collections::{Collection, CollectionKind, MapType};
pub use declarations::{
    BoxedPayload, Declarations, DeclaredHolders, DeclaredParts, DeclaredTypes, EnumCases,
    EnumDefinition, EnumTable, MutBorrows, PayloadPosition, RestoredGeneric, SharingHolders,
    StoringConstructor, StructDefinition, StructTable, TraitDeclarations, TypeDeclarations,
    UnderlyingStruct, VariantDefinition, VariantPayload,
};
pub use field_copies::{FieldCopies, JudgedDefinitions, PlacedCopies, PlacedCopy};
pub use fields::{
    AccessPath, AccessStep, FieldGetterName, FieldOrder, FieldPlace, FieldReadSettlement,
    FieldTraitPlan, FieldTraits, ReadKind, WrittenRoot,
};
pub use instantiation::{
    EndlessInstantiationCheck, InstantiationReport, Pinning, UndecidedGenerics, UnreachedBodies,
    UseKind,
};
pub use literals::LiteralPrimitives;
pub use obligations::Implementor;
pub use owners::{
    Destructors, MethodLifetimes, Regions, ResultRegions, StoredFlows, TraitMethodLifetimes,
};
pub use passing::{
    ArgumentChange, ArgumentUsage, ExtraLayers, ModeDemands, ModeWalk, ParamMode, ParameterBorrows,
    ParameterCopy, ParameterModes, ParameterRole, Parameterized, PassedCall, PassedCallMut,
    ReadUsage, StoredLenders,
};
pub use patterns::PatternPartTypes;
pub use program::{
    CalledFunction, DefinitionEntry, DefinitionGraph, DefinitionLookup, DefinitionTable,
    FormResult, FormResults, MacroCodeGraph, MainResult, ParameterBounds, PreludeBindings,
    ProgramDefinitions, ProgramReach,
};
pub use rounds::{
    BodyFailures, CheckRun, CheckedRun, InheritedRules, LearnedFacts, RefusedRun, RunRules,
};
pub use rust_types::{
    BorrowingTypes, OpaqueTypes, Pipelines, RustDefinedTypes, RustType, RustTypeTable,
};
pub use schemes::{DroppedInlineSchemes, InlineSchemes, KeptInlineSchemes, MentionedGenerics};
pub use signatures::ReceiverKind;
pub use templates::{
    ClauseChoice, PositionTie, RustLeaf, SyntheticTemplate, TemplateBorrows, TemplateLeaf,
    TemplateName, TemplateRead, TemplateTies,
};
pub use traits::{
    AssociatedType, CandidateAnswer, CloneRules, CopyRules, GenericAnswer, ImplPosition,
    ImplSelection, InferableDerives, InferredCopies, LoweredRows, OpenAnswer, ProjectionTable,
    RustTrait, StructuralTrait, StructuralUse, StructuralUses, TraitMethodInfo, TraitTable,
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
pub use views::{HeldViewBorrow, PassedReference, TextViewRow, TextViews, ViewCoercion};
