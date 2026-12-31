mod arm_coverage;
mod call_arguments;
mod closure_type;
mod facts;
mod places;
mod traits;
mod try_error_conversion;
#[allow(clippy::module_inception)]
mod typed;
mod typed_argument;
mod typed_assignment;
mod typed_binder;
mod typed_conversion;
mod typed_leaf;
mod typed_module_builder;
mod typed_pattern;
mod walk;

pub(super) use arm_coverage::ArmCoverage;
pub(super) use call_arguments::CallArguments;
pub use closure_type::ClosureType;
pub(super) use facts::{Coercions, PendingChecks, TypeTextOperand, TypeTexts};
pub use facts::{OwnershipFacts, PendingModeCheck, SingleInstantiations};
pub(super) use places::PlaceTypes;
pub use places::{
    BorrowedIndex, ChangedRoot, CopiedOut, FunctionCopy, LentPlaces, OwnedPlace, WholeWrite,
    WrittenBorrows,
};
pub use traits::{
    TypedAssociatedType, TypedImplMethod, TypedTrait, TypedTraitImpl, TypedTraitMethod,
};
pub use try_error_conversion::TryErrorConversion;
pub(super) use typed::LetValue;
pub use typed::{
    Borrow, TypedArgument, TypedArm, TypedAssignment, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedMatch, TypedModule,
    TypedPattern, TypedPatternKind, TypedProgram, TypedStructExpr,
};
pub use typed_conversion::TypedConversion;
pub use typed_leaf::TypedLeaf;
pub(super) use typed_module_builder::TypedModuleBuilder;
pub(super) use walk::BodyHeldTypes;
pub use walk::{
    CheckedParameters, HeldGenerics, ReturnedFrom, ReturnedValues, SoughtLocals, TailCalls,
    TailRecurrence,
};
