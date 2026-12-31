mod calls;
mod capabilities;
mod closures;
mod collections;
mod constructions;
mod control;
mod expression_form;
mod fields;
#[cfg(test)]
mod form_fixtures;
mod form_selection;
mod iteration;
mod maps;
mod places;
mod propagation;
mod synthetic_call;
mod values;
mod vectors;

#[cfg(test)]
use calls::ArgumentListFixture;
pub(super) use calls::ExpectedChild;
use calls::{Application, ArgumentListTyping, ArgumentTyping, CopiedOptionTyping, PassedArgument};
pub(super) use capabilities::{
    AnnotationLowering, ArgumentPassings, Bindings, BorrowedItemsExplanations, BorrowedStringViews,
    BoxCoercion, BoxedTypes, CalleeFunctions, CalleeParameterFacts, CalleePassings, CalleeTexts,
    ChangedArguments, ChildTyping, ClosureResultViewing, CollectionAssumptions, CollectionLookups,
    CopyDemands, CopyOnlyUnknowns, CopyTypes, CopyValues, DeclaredFieldReads, DeferredCallChecks,
    DeferredKeyBorrows, ExpectedBorrows, ExpectedChildTyping, FieldMoves, FieldReadSources,
    FunctionCopying, FunctionFrames, FunctionValueWrappers, GlobalReferences, IteratorItems,
    IteratorShapes, LiteralChecks, LiteralDefaultNotes, LiteralKinds, LiteralParameterDefaults,
    LiteralUnknowns, LocalScope, LocalTypes, MacroFieldReads, MacroOriginLookups, MapKeyTraits,
    MatchJudging, MissingTraitReports, Obligations, OpenUnknowns, OpenWrites, OperandTyping,
    OptionShapes, PairParts, PairShapes, ParameterSharing, PastedTypes, PatternLowering,
    PlaceReads, PlainTypeDisplays, PrivateFields, ProgramRustTypeLookups, RecurTargets,
    RecursiveTryWarnings, ReferenceLayers, ReferentCollections, ReportedErrors,
    SchemeInstantiation, ShallowResolution, SharedPassingRules, SliceShapes, SmallCopies,
    StringViewRules, StructBases, StructDeclarations, TemplateSchemes, TextViewing,
    TraitSatisfaction, TryConversions, TrySources, TryTargets, TypeArguments, TypeCoercions,
    TypeDisplays, TypeFitting, TypeTextRecords, TypeUnification, UnificationTrials,
    UnknownResolution, Unknowns, UpdateBounds, VariantArms, VariantOwners, VariantSites,
    VectorBases, VectorShapes,
};
use capabilities::{
    ClosureArguments, CollectionItemLookups, CollectionItems, CopiedOptions, FieldSteps,
    FunctionValues, IteratedArguments, KeyBorrows, MapKeys, PathWalks, PlaceWrites,
    SyntheticCallSteps,
};
use closures::{ClosureLiteral, ExpectedFunction};
#[cfg(test)]
pub(super) use collections::CollectionFixtures;
use collections::StringPushTyping;
pub(super) use collections::{CollectionCallTyping, PairPartRead, StringPush, WriteCollection};
use constructions::{
    LabeledVariantConstruction, StructConstruction, StructConstructionTyping, StructUpdate,
    StructUpdateTyping, UpdatedOwner, VariantConstruction,
};
use control::{
    Body, BodyTyping, Conditional, IfOperands, MatchedText, PatternMatch, Recurrence, Sequence,
};
pub(super) use expression_form::ExpressionForm;
pub(super) use fields::FieldOwnerTyping;
use fields::{EnteredField, FieldAccess, FieldAccessTyping, FieldStepTyping};
#[cfg(test)]
use form_fixtures::FormFixtures;
pub(super) use form_selection::FormSelection;
pub(super) use iteration::{CollectionIteration, MapIteration};
use iteration::{
    CollectionIterationTyping, CopiedItems, IteratedArgumentTyping, MapIterationTyping,
    SliceIteration, SliceIterationTyping,
};
pub(super) use maps::{Association, KeyBorrow, KeyBorrowCheck, MapKeyRules, MapLookup, MapUpdate};
use maps::{AssociationTyping, MapLookupTyping, PassedQuery};
use places::{
    BorrowedStruct, PathProblems, PathWalkTyping, PathWriteTyping, PlaceType, WalkedKey,
    WalkedPath, WholePlaceWriteTyping,
};
pub(super) use places::{PathWrite, WholePlaceWrite};
use propagation::Propagation;
pub(super) use propagation::{RecursiveTryWarning, TryConversion, TrySource, TryTarget};
use synthetic_call::{SyntheticCall, SyntheticCalls};
use values::{Borrowing, Dereference, TypeTextRequest, VariableTyping};
pub(super) use values::{InlineRust, LiteralValue, VariableReference};
pub(super) use vectors::{OpenSetAt, SliceGet, VectorPush};
use vectors::{OpenSetAtSelection, OpenSetAtTyping, SliceGetTyping, VectorPushTyping};
