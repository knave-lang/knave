use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::diagnostic_output::{DiagnosticOutput, MessageOutput};
use crate::diagnostic::{DiagnosticRenderer, Diagnostics};
use crate::source::SourceMap;

pub struct DistinctOutput {
    inner: Rc<dyn DiagnosticOutput>,
    written: RefCell<FxHashSet<String>>,
}

impl DistinctOutput {
    pub fn new(inner: Rc<dyn DiagnosticOutput>) -> Self {
        Self {
            inner,
            written: RefCell::default(),
        }
    }
}

impl MessageOutput for DistinctOutput {}

impl DiagnosticOutput for DistinctOutput {
    fn write(&self, sources: &SourceMap, diagnostics: &Diagnostics) {
        let renderer = DiagnosticRenderer::plain(sources);
        let mut written = self.written.borrow_mut();
        let mut unwritten = diagnostics.clone();
        unwritten.retain(|diagnostic| written.insert(renderer.render(diagnostic)));
        if !unwritten.is_empty() {
            self.inner.write(sources, &unwritten);
        }
    }

    fn write_note(&self, sources: &SourceMap, message: &str) {
        self.inner.write_note(sources, message);
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::DistinctOutput;
    use crate::cli::diagnostic_output::DiagnosticOutput;
    use crate::cli::recorded_output::RecordedOutput;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::{SourceMap, Span};

    struct DistinctFixture {
        sources: SourceMap,
        span: Span,
        recorded: Rc<RecordedOutput>,
        output: DistinctOutput,
    }

    impl DistinctFixture {
        fn new() -> Self {
            let mut sources = SourceMap::default();
            let text = "(defn spare () (+ 1 \"x\"))\n";
            let source = sources.add("src/lib.knv", text);
            let recorded = Rc::new(RecordedOutput::default());
            let output = DistinctOutput::new(Rc::clone(&recorded) as Rc<dyn DiagnosticOutput>);
            Self {
                sources,
                span: Span::new(source, 0..text.len()),
                recorded,
                output,
            }
        }

        fn write(&self, messages: &[&str]) {
            let mut diagnostics = Diagnostics::default();
            for message in messages {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::UNBOUND_NAME,
                    *message,
                    Label::new(self.span, "here"),
                ));
            }
            self.output.write(&self.sources, &diagnostics);
        }
    }

    #[test]
    fn a_diagnostic_that_a_second_crate_repeats_prints_once() {
        let fixture = DistinctFixture::new();
        fixture.write(&["an error"]);
        fixture.write(&["an error"]);
        assert_eq!(fixture.recorded.writes(), ["1 diagnostics"]);
    }

    #[test]
    fn a_second_crate_prints_only_its_new_diagnostics() {
        let fixture = DistinctFixture::new();
        fixture.write(&["an error"]);
        fixture.write(&["an error", "another error"]);
        assert_eq!(
            fixture.recorded.writes(),
            ["1 diagnostics", "1 diagnostics"]
        );
    }
}
