use rustc_hash::FxHashMap;

use super::copy_site::CopySite;

#[derive(Default)]
pub(in crate::types::field_copies) struct SiteReadings {
    read: FxHashMap<CopySite, usize>,
}

impl SiteReadings {
    pub(in crate::types::field_copies) fn next(&mut self, site: &CopySite) -> usize {
        let read = self.read.entry(site.clone()).or_default();
        let reading = *read;
        *read += 1;
        reading
    }
}
