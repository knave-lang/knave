use super::definition_queries::DefinitionQueries;
use super::expansion_callbacks::ExpansionCallbacks;
use super::global_values::GlobalValues;
use super::module_notes::ModuleNotes;
use super::module_queries::ModuleQueries;
use super::name_comparison::NameComparison;
use super::source_queries::SourceQueries;
use super::warnings::Warnings;

pub trait HostGroup {
    type Facet<'f>: ?Sized;
}

pub trait Lent<H>: HostGroup {
    fn lend<T>(
        _host: &mut H,
        _use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        None
    }
}

impl HostGroup for dyn GlobalValues {
    type Facet<'f> = dyn GlobalValues + 'f;
}

impl HostGroup for dyn ModuleQueries {
    type Facet<'f> = dyn ModuleQueries + 'f;
}

impl HostGroup for dyn DefinitionQueries {
    type Facet<'f> = dyn DefinitionQueries + 'f;
}

impl HostGroup for dyn ModuleNotes {
    type Facet<'f> = dyn ModuleNotes + 'f;
}

impl HostGroup for dyn NameComparison {
    type Facet<'f> = dyn NameComparison + 'f;
}

impl HostGroup for dyn ExpansionCallbacks {
    type Facet<'f> = dyn ExpansionCallbacks + 'f;
}

impl HostGroup for dyn SourceQueries {
    type Facet<'f> = dyn SourceQueries + 'f;
}

impl HostGroup for dyn Warnings {
    type Facet<'f> = dyn Warnings + 'f;
}
