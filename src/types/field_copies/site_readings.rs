use rustc_hash::FxHashMap;

use super::copy_site::CopySite;

#[derive(Default)]
pub(super) struct SiteReadings {
    read: FxHashMap<CopySite, usize>,
}

impl SiteReadings {
    pub(super) fn next(&mut self, site: &CopySite) -> usize {
        let read = self.read.entry(site.clone()).or_default();
        let reading = *read;
        *read += 1;
        reading
    }
}
