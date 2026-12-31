mod binding;
mod display;
mod generic_id;
mod lifetime_ties;
mod rebuilt_type;
mod scheme_bindings;
mod scheme_match;
#[allow(clippy::module_inception)]
mod ty;
mod type_lifetimes;
mod unborrowed;

pub use binding::GenericBinding;
pub use display::{
    NameDisplay, PastedType, SpelledApart, SuggestedType, TextSpelling, TypeDisplay, TypePaster,
};
pub(super) use display::{NeededTrait, OwnerName, QuotedNames};
pub use generic_id::GenericId;
pub use lifetime_ties::LifetimeTies;
pub(super) use rebuilt_type::RebuiltType;
pub use scheme_bindings::SchemeBindings;
pub(super) use scheme_match::SchemeMatch;
pub use ty::{Bound, GenericParam, Lifetime, Scheme, Type, TypeVar};
pub use type_lifetimes::TypeLifetimes;
pub use unborrowed::Unborrowed;
