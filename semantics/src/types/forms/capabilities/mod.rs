mod calls;
mod children;
mod collections;
mod copies;
mod fields;
mod literals;
mod map_keys;
mod places;
mod propagation;
mod reports;
mod scope;
mod shapes;
mod traits;
mod unknowns;
mod variants;
mod views;

pub(in crate::types) use calls::{
    ArgumentPassings, CalleeParameterFacts, CalleePassings, CalleeTexts, ChangedArguments,
    DeferredCallChecks, ExpectedBorrows, ParameterSharing, ReferenceLayers, SharedPassingRules,
};
pub(super) use calls::{ClosureArguments, SyntheticCallSteps};
pub(in crate::types) use children::{ChildTyping, ExpectedChildTyping, OperandTyping};
pub(in crate::types) use collections::{
    CollectionAssumptions, CollectionLookups, IteratorItems, PairParts, ReferentCollections,
    VectorBases,
};
pub(super) use collections::{CollectionItemLookups, CollectionItems, IteratedArguments};
pub(super) use copies::CopiedOptions;
pub(in crate::types) use copies::{
    CopyDemands, CopyTypes, CopyValues, FunctionCopying, SmallCopies,
};
pub(super) use fields::FieldSteps;
pub(in crate::types) use fields::{
    DeclaredFieldReads, FieldMoves, FieldReadSources, MacroFieldReads, PrivateFields, StructBases,
    StructDeclarations, UpdateBounds,
};
pub(in crate::types) use literals::{
    LiteralChecks, LiteralDefaultNotes, LiteralKinds, LiteralParameterDefaults, LiteralUnknowns,
};
pub(in crate::types) use map_keys::{DeferredKeyBorrows, MapKeyTraits};
pub(super) use map_keys::{KeyBorrows, MapKeys};
pub(in crate::types) use places::{OpenWrites, PlaceReads};
pub(super) use places::{PathWalks, PlaceWrites};
pub(in crate::types) use propagation::{
    RecursiveTryWarnings, TryConversions, TrySources, TryTargets,
};
pub(in crate::types) use reports::{
    BorrowedItemsExplanations, MacroOriginLookups, PastedTypes, PlainTypeDisplays, ReportedErrors,
    TypeDisplays, TypeTextRecords,
};
pub(super) use scope::FunctionValues;
pub(in crate::types) use scope::{
    AnnotationLowering, Bindings, CalleeFunctions, FunctionFrames, FunctionValueWrappers,
    GlobalReferences, LocalScope, LocalTypes, RecurTargets, SchemeInstantiation, TemplateSchemes,
};
pub(in crate::types) use shapes::{
    IteratorShapes, OptionShapes, PairShapes, SliceShapes, VectorShapes,
};
pub(in crate::types) use traits::{
    BoxCoercion, BoxedTypes, MissingTraitReports, Obligations, ProgramRustTypeLookups,
    TraitSatisfaction,
};
pub(in crate::types) use unknowns::{
    CopyOnlyUnknowns, OpenUnknowns, ShallowResolution, TypeArguments, TypeCoercions, TypeFitting,
    TypeUnification, UnificationTrials, UnknownResolution, Unknowns,
};
pub(in crate::types) use variants::{
    MatchJudging, PatternLowering, VariantArms, VariantOwners, VariantSites,
};
pub(in crate::types) use views::{
    BorrowedStringViews, ClosureResultViewing, StringViewRules, TextViewing,
};
