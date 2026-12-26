use super::region_form::RegionForm;
use super::region_paths::RegionPaths;

pub(super) struct Region<'t> {
    pub form: RegionForm,
    pub closer: Option<char>,
    pub label: Option<&'t str>,
    pub paths: RegionPaths,
}

impl Region<'_> {
    pub fn of(form: RegionForm) -> Self {
        Self {
            form,
            closer: None,
            label: None,
            paths: RegionPaths::default(),
        }
    }
}
