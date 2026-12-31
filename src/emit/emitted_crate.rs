use super::emission_work::EmissionWork;
use super::fragment::Fragment;
use super::panic_report::PanicReport;
use super::writer::{RustWriter, SpanMap};
use crate::source::SourceMap;

pub struct EmittedCrate {
    pub code: String,
    pub span_map: SpanMap,
    pub names: Vec<(String, String)>,
    pub emission: EmissionWork,
}

impl EmittedCrate {
    pub(super) fn written(
        fragments: &[Fragment],
        names: Vec<(String, String)>,
        emission: EmissionWork,
    ) -> Self {
        let mut writer = RustWriter::default();
        writer.write(fragments);
        let (code, span_map) = writer.finish();
        Self {
            code,
            span_map,
            names,
            emission,
        }
    }

    #[inline(never)]
    pub fn with_panic_report(mut self, sources: &SourceMap) -> Self {
        let report = PanicReport::of(&self.code, &self.span_map, sources);
        report.write_at_the_end_of(&mut self.code);
        self
    }
}
