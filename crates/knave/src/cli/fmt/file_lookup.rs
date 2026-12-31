use crate::diagnostic::Diagnostics;
use crate::format::{FormattedSource, ModuleLookup};

pub struct FileLookup {
    modules: ModuleLookup,
    project_load: ProjectLoad,
}

enum ProjectLoad {
    LoadedOrAbsent,
    Failed,
}

impl FileLookup {
    pub fn searching(modules: ModuleLookup) -> Self {
        Self {
            modules,
            project_load: ProjectLoad::LoadedOrAbsent,
        }
    }

    pub fn after_failed_project_load(modules: ModuleLookup) -> Self {
        Self {
            modules,
            project_load: ProjectLoad::Failed,
        }
    }

    pub fn modules(&self) -> &ModuleLookup {
        &self.modules
    }

    pub fn warnings_of(&self, formatted: &FormattedSource) -> Diagnostics {
        let mut warnings = match self.project_load {
            ProjectLoad::LoadedOrAbsent => formatted.missing_modules.clone(),
            ProjectLoad::Failed => Diagnostics::default(),
        };
        warnings.extend(formatted.warnings.clone());
        warnings
    }
}
