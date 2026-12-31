use super::type_argument_holes::TypeArgumentHoles;
use super::type_holes::TypeHoles;
use super::type_links::TypeLinks;

pub(in crate::types::stated_types) struct OpenTypes<'p> {
    pub(in crate::types::stated_types) holes: TypeHoles<'p>,
    pub(in crate::types::stated_types) links: TypeLinks<'p>,
    pub(in crate::types::stated_types) type_arguments: TypeArgumentHoles,
}
