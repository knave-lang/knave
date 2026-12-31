mod declared_name;
mod rejected_definitions;

use crate::expand::duplicate_definitions::DuplicateDefinitions;
pub(in crate::expand) use declared_name::DeclaredName;
pub(in crate::expand) use rejected_definitions::RejectedDefinitions;

#[derive(Default)]
pub(in crate::expand) struct FailedDefinitions {
    pub(in crate::expand) declared: Vec<DeclaredName>,
    pub(in crate::expand) rejected: RejectedDefinitions,
    pub(in crate::expand) duplicates: DuplicateDefinitions,
}
