use std::ops::Range;
use std::path::Path;

use crate::cli::exit_status::ExitStatus;
use crate::cli::standard_error::StandardError;
use crate::cli::terminal::{SourceLoader, Terminal};
use crate::expand::ExpansionSession;
use crate::source::{SourceId, Span, TextPosition};

pub struct FormsText {
    name: String,
    text: String,
    position: Option<TextPosition>,
}

impl FormsText {
    const SOURCE_NAME: &'static str = "<eval>";

    pub fn new(text: String, position: Option<TextPosition>) -> Self {
        Self::named(Self::SOURCE_NAME.to_string(), text, position)
    }

    pub fn named(name: String, text: String, position: Option<TextPosition>) -> Self {
        Self {
            name,
            text,
            position,
        }
    }

    pub fn ranges(
        &self,
        terminal: &Terminal,
        module: &Path,
        module_source: SourceId,
    ) -> Result<Vec<Range<usize>>, ExitStatus> {
        let mut scratch = terminal.scratch();
        let module_text = terminal.source_file(module_source).text().to_string();
        let mut sources = scratch.sources();
        let enclosing = sources.add(module.display(), module_text);
        let source = self.add_to(&mut sources, enclosing, module)?;
        let forms = sources.read(source)?;
        Ok(forms.iter().map(|form| form.span().range()).collect())
    }

    fn add_to(
        &self,
        sources: &mut SourceLoader<'_>,
        enclosing: SourceId,
        module: &Path,
    ) -> Result<SourceId, ExitStatus> {
        let Some(position) = self.position else {
            return Ok(sources.add(&self.name, &self.text));
        };
        sources
            .add_inside(enclosing, position, &self.text)
            .ok_or_else(|| Self::report_misplaced(module, position))
    }

    pub fn add_to_session(&self, session: &mut ExpansionSession<'_>, module: SourceId) -> SourceId {
        match self.position {
            Some(position) => session
                .add_source_inside(module, position, &self.text)
                .expect("the forms were found at their position before expansion"),
            None => session.add_source(&self.name, &self.text),
        }
    }

    pub fn enclosing(&self, module: SourceId) -> Option<SourceId> {
        self.position.map(|_| module)
    }

    pub fn module_spans(&self, module: SourceId, ranges: &[Range<usize>]) -> Vec<Span> {
        if self.position.is_none() {
            return Vec::new();
        }
        ranges
            .iter()
            .map(|range| Span::new(module, range.clone()))
            .collect()
    }

    fn report_misplaced(module: &Path, position: TextPosition) -> ExitStatus {
        StandardError::write_line(format_args!(
            "error: the forms are not the text of `{}` at {position}",
            module.display()
        ));
        ExitStatus::UsageError
    }
}
