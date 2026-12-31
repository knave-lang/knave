#[allow(clippy::module_inception)]
mod display;
mod name_display;
mod needed_trait;
mod owner_name;
mod pasted_type;
mod quoted_names;
mod spelled_apart;
mod type_paster;

pub use display::{TextSpelling, TypeDisplay};
pub use name_display::NameDisplay;
pub(in crate::types) use needed_trait::NeededTrait;
pub(in crate::types) use owner_name::OwnerName;
pub use pasted_type::{PastedType, SuggestedType};
pub(in crate::types) use quoted_names::QuotedNames;
pub use spelled_apart::SpelledApart;
pub use type_paster::TypePaster;
