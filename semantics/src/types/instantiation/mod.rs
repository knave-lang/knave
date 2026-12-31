mod code;
mod emitted;
mod endless;
mod function_uses;
mod impl_arguments;
mod implementations;
mod instance;
mod instantiation_path;
mod instantiation_search;
mod instantiation_step;
mod needed_instances;
mod needs;
mod passed_instance;
mod pinning;
mod required_instances;
mod type_shape;

use code::{CalledTemplates, CompiledBodies, SoughtBodyUses, SoughtUses};
use emitted::{
    EmittedArgument, EmittedBranches, EmittedCalls, EmittedGenerics, EmittedLocals, EmittedResult,
};
pub use endless::EndlessInstantiationCheck;
#[cfg(test)]
pub(super) use function_uses::FunctionUsesFixture;
pub use function_uses::UseKind;
pub(super) use function_uses::{DefinitionUses, FunctionUses, SitedUse, StructPassage};
use function_uses::{LiteralGenerics, PassingWriter, UseResolution, UseSite, UseTypes};
use impl_arguments::{ImplArgumentSearch, ImplArguments};
use implementations::{DeclaredMethod, Implementations, TemplateBounds, TemplateSignature};
use instance::Instance;
use instantiation_path::InstantiationPath;
use instantiation_search::InstantiationSearch;
use instantiation_step::InstantiationStep;
use needed_instances::NeededInstances;
use needs::{AggregateTypes, BodyNeeds, ContainerView, Need, NeedTarget, PassedType};
use passed_instance::PassedInstance;
use pinning::InstantiationTarget;
pub(super) use pinning::{GivenType, GivenTypes, KnownUnreached, OpenScheme, UnreachedFunctions};
pub use pinning::{InstantiationReport, Pinning, UndecidedGenerics, UnreachedBodies};
use required_instances::RequiredInstances;
use type_shape::TypeShape;
