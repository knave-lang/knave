mod binders;
mod definition_signatures;
mod lifetime_problems;
mod lowered_binders;
mod lowered_impl;
mod methods;
mod result_borrow_source;
mod scheme_lowering;
mod signature_owner;
mod signature_scheme;
mod text_place;
mod written_signatures;
mod written_types;

pub(super) use binders::UnheldBinder;
use binders::{GivenHolders, HeldBinders, UnheldAt};
pub(super) use definition_signatures::DefinitionSignatures;
use lowered_binders::LoweredBinders;
pub(super) use lowered_impl::LoweredImpl;
pub use methods::ReceiverKind;
pub(super) use methods::{MethodSignature, ReceiverScheme, SelflessMethod, SelflessMethods};
pub(super) use signature_owner::SignatureOwner;
pub(super) use text_place::TextPlace;
pub(super) use written_signatures::WrittenSignatures;
use written_types::WrittenTypeVariables;
#[cfg(test)]
pub(super) use written_types::{CollectedProgramFixture, WrittenTypeFixture};
pub(super) use written_types::{
    TraitArguments, UnsizedArguments, WrittenExtent, WrittenParameter, WrittenParameters,
    WrittenParts, WrittenTypeFacts, WrittenTypeLowering, WrittenTypeOwners, WrittenTypeRecords,
};
