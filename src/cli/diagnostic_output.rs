mod message_output;
mod standard_error_messages;

use std::sync::Arc;

use anstream::ColorChoice;

use super::exit_status::ExitStatus;
use super::json_replies::{JsonObject, JsonReplies};
use super::standard_error::StandardError;
use crate::diagnostic::{Diagnostic, DiagnosticRenderer, Diagnostics, FinishedMessage};
use crate::source::{SourceKind, SourceMap, TextPosition};
pub use message_output::MessageOutput;
pub use standard_error_messages::StandardErrorMessages;

pub trait DiagnosticOutput: MessageOutput {
    fn write(&self, sources: &SourceMap, diagnostics: &Diagnostics);
    fn write_note(&self, sources: &SourceMap, message: &str);

    fn write_after_earlier(&self, sources: &SourceMap, diagnostics: &Diagnostics) {
        self.write(sources, diagnostics);
    }

    fn report(&self, sources: &SourceMap, diagnostics: &Diagnostics) -> ExitStatus {
        if !diagnostics.has_errors() {
            return ExitStatus::Success;
        }
        self.write(sources, diagnostics);
        ExitStatus::ProgramErrors
    }

    fn print(&self, sources: &SourceMap, diagnostics: &Diagnostics) -> ExitStatus {
        if diagnostics.is_empty() {
            return ExitStatus::Success;
        }
        self.write(sources, diagnostics);
        match diagnostics.has_errors() {
            true => ExitStatus::ProgramErrors,
            false => ExitStatus::Success,
        }
    }
}

pub struct RenderedDiagnostics {
    standard_error: ColorChoice,
}

pub struct JsonDiagnostics {
    replies: Arc<JsonReplies>,
}

struct JsonDiagnostic<'a> {
    sources: &'a SourceMap,
    renderer: DiagnosticRenderer<'a>,
}

impl MessageOutput for RenderedDiagnostics {}

impl DiagnosticOutput for RenderedDiagnostics {
    fn write(&self, sources: &SourceMap, diagnostics: &Diagnostics) {
        StandardError::write_line(self.render_in_source_order(sources, diagnostics));
    }

    fn write_note(&self, sources: &SourceMap, message: &str) {
        StandardError::write_line(self.renderer(sources).render_note(message));
    }

    fn write_after_earlier(&self, sources: &SourceMap, diagnostics: &Diagnostics) {
        StandardError::write_line(Self::BLANK_LINE);
        self.write(sources, diagnostics);
    }
}

impl RenderedDiagnostics {
    const BLANK_LINE: &'static str = "";
    const SEPARATOR: &'static str = "\n\n";

    pub fn new(standard_error: ColorChoice) -> Self {
        Self { standard_error }
    }

    fn render_in_source_order(&self, sources: &SourceMap, diagnostics: &Diagnostics) -> String {
        let renderer = self.renderer(sources);
        let sections: Vec<String> = diagnostics
            .in_source_order()
            .into_iter()
            .map(|diagnostic| renderer.render(diagnostic))
            .collect();
        sections.join(Self::SEPARATOR)
    }

    fn renderer<'a>(&self, sources: &'a SourceMap) -> DiagnosticRenderer<'a> {
        match self.standard_error {
            ColorChoice::Never => DiagnosticRenderer::plain(sources),
            _ => DiagnosticRenderer::styled(sources),
        }
    }
}

impl JsonDiagnostics {
    const FIELD: &'static str = "diagnostics";

    pub fn new(replies: Arc<JsonReplies>) -> Self {
        Self { replies }
    }
}

impl MessageOutput for JsonDiagnostics {}

impl DiagnosticOutput for JsonDiagnostics {
    fn write(&self, sources: &SourceMap, diagnostics: &Diagnostics) {
        let json = JsonDiagnostic::new(sources);
        let entries: Vec<JsonObject> = diagnostics
            .in_source_order()
            .into_iter()
            .map(|diagnostic| json.of(diagnostic))
            .collect();
        let reply = JsonObject::listing(Self::FIELD, entries);
        let _ = self.replies.send(reply);
    }

    fn write_note(&self, sources: &SourceMap, message: &str) {
        StandardError::write_line(DiagnosticRenderer::plain(sources).render_note(message));
    }
}

impl<'a> JsonDiagnostic<'a> {
    fn new(sources: &'a SourceMap) -> Self {
        Self {
            sources,
            renderer: DiagnosticRenderer::plain(sources),
        }
    }

    fn of(&self, diagnostic: &Diagnostic) -> JsonObject {
        let finished = FinishedMessage::of(diagnostic);
        let diagnostic = finished.diagnostic();
        let severity = JsonObject::new("severity", diagnostic.severity().name());
        let coded = match diagnostic.code() {
            Some(code) => severity.with("code", code.as_str()),
            None => severity,
        };
        let placed = self.with_place(coded.with("message", diagnostic.title()), diagnostic);
        placed.with("rendered", self.renderer.render(diagnostic))
    }

    fn with_place(&self, object: JsonObject, diagnostic: &Diagnostic) -> JsonObject {
        let span = diagnostic.primary().span();
        let file = self.sources.file(span.source());
        let named = object.with("file", file.name());
        if file.kind() == SourceKind::Folder {
            return named;
        }
        let start = TextPosition::of_offset(file.text(), span.range().start);
        let end = TextPosition::of_offset(file.text(), span.range().end);
        named
            .with("line", start.line())
            .with("column", start.column())
            .with("end_line", end.line())
            .with("end_column", end.column())
    }
}

#[cfg(test)]
mod tests {
    use super::JsonDiagnostic;
    use crate::core::ModulePath;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Label, PlacedName};
    use crate::source::{SourceId, SourceMap, Span};

    struct JsonFixture;

    impl JsonFixture {
        fn warning_at(sources: &SourceMap, source: SourceId) -> serde_json::Value {
            Self::warning_titled("a title", sources, source)
        }

        fn warning_titled(title: &str, sources: &SourceMap, source: SourceId) -> serde_json::Value {
            let warning = Diagnostic::warning(
                DiagnosticCode::UNUSED_BINDING,
                title,
                Label::new(Span::new(source, 0..0), "a label"),
            );
            let object = JsonDiagnostic::new(sources).of(&warning).to_string();
            serde_json::from_str(&object).expect("a diagnostic is a JSON object")
        }
    }

    #[test]
    fn a_folder_has_a_file_and_no_position() {
        let mut sources = SourceMap::default();
        let folder = sources.add_folder("src/");
        let object = JsonFixture::warning_at(&sources, folder);
        assert_eq!(object["file"], "src/");
        for position in ["line", "column", "end_line", "end_column"] {
            assert!(object.get(position).is_none(), "{object}");
        }
    }

    #[test]
    fn a_file_has_a_position() {
        let mut sources = SourceMap::default();
        let file = sources.add("src/main.knv", "");
        let object = JsonFixture::warning_at(&sources, file);
        assert_eq!(object["file"], "src/main.knv");
        assert_eq!(object["line"], 1);
        assert_eq!(object["end_column"], 1);
    }

    #[test]
    fn a_message_names_the_module_of_each_same_named_type() {
        let mut sources = SourceMap::default();
        let file = sources.add("src/main.knv", "");
        let [map, screen] = ["map", "screen"]
            .map(|module| PlacedName::new(&ModulePath::new(module), "point").to_string());
        let title = format!("expected `{map}`, found `{screen}`");
        let object = JsonFixture::warning_titled(&title, &sources, file);
        assert_eq!(
            object["message"],
            "expected `map/point`, found `screen/point`"
        );
    }
}
