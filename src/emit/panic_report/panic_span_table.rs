use super::panic_locations::PanicLocations;
use super::panic_range::PanicRange;
use super::panic_span_encoding::PanicSpanEncoding;
use super::rust_positions::RustPositions;
use crate::emit::emitted_code::EmittedCode;
use crate::emit::writer::SpanMap;
use crate::source::{LineStarts, SourceId, SourceMap, Span};

struct SpannedFile<'a> {
    id: SourceId,
    name: &'a str,
    line_starts: LineStarts,
}

pub struct PanicSpanTable<'a> {
    code: &'a str,
    positions: RustPositions<'a>,
    sources: &'a SourceMap,
    files: Vec<SpannedFile<'a>>,
    encoded: String,
    last_line: usize,
}

impl<'a> PanicSpanTable<'a> {
    pub fn new(code: &'a str, sources: &'a SourceMap) -> Self {
        Self {
            code,
            positions: RustPositions::new(code),
            sources,
            files: Vec::new(),
            encoded: String::new(),
            last_line: 1,
        }
    }

    pub fn line_of(mut self, span_map: &SpanMap) -> String {
        let mut locations = PanicLocations::new(self.code);
        for (written, span) in span_map.in_order_of_end() {
            if let Some(panic) = locations.range_of(written) {
                self.push(&panic, span);
            }
        }
        self.line()
    }

    fn push(&mut self, PanicRange { range, kinds }: &PanicRange, span: Span) {
        let end = self.positions.end(range.end);
        let start = self.positions.start_before_end(range.start);
        let file = self.file(span.source());
        let source = self.files[file].line_starts.position(span.range().start);
        for number in [
            kinds.number(),
            end.line() - self.last_line,
            end.line() - start.line(),
            start.column(),
            end.column(),
            file,
            source.line(),
            source.column(),
        ] {
            self.push_number(number);
        }
        self.last_line = end.line();
    }

    fn file(&mut self, id: SourceId) -> usize {
        let known = self.files.iter().rposition(|file| file.id == id);
        known.unwrap_or_else(|| self.add_file(id))
    }

    fn add_file(&mut self, id: SourceId) -> usize {
        let file = self.sources.file(id);
        self.files.push(SpannedFile {
            id,
            name: file.name(),
            line_starts: LineStarts::of(file.text()),
        });
        self.files.len() - 1
    }

    fn push_number(&mut self, mut number: usize) {
        while number >= PanicSpanEncoding::CONTINUES {
            self.push_symbol(number % PanicSpanEncoding::CONTINUES + PanicSpanEncoding::CONTINUES);
            number >>= PanicSpanEncoding::PAYLOAD_BITS;
        }
        self.push_symbol(number);
    }

    fn push_symbol(&mut self, symbol: usize) {
        let offset = u8::try_from(symbol).expect("a symbol fits in six bits");
        self.encoded
            .push(char::from(PanicSpanEncoding::FIRST_SYMBOL + offset));
    }

    fn line(self) -> String {
        let files: Vec<&str> = self.files.iter().map(|file| file.name).collect();
        format!(
            "impl {}PanicReport {{ const FILES: &'static [&'static str] = &{files:?}; const ENCODED: &'static str = r\"{}\"; }}\n",
            EmittedCode::RUNTIME_PATH,
            self.encoded
        )
    }
}

#[cfg(test)]
mod tests {
    use super::PanicSpanTable;
    use crate::emit::fragment::Fragment;
    use crate::emit::panic_report::panic_span_encoding::PanicSpanEncoding;
    use crate::emit::writer::RustWriter;
    use crate::source::{SourceMap, Span};

    struct TableFixture {
        sources: SourceMap,
        fragments: Vec<Fragment>,
    }

    impl TableFixture {
        fn new() -> Self {
            Self {
                sources: SourceMap::default(),
                fragments: Vec::new(),
            }
        }

        fn writing(mut self, rust: &str, file: &str, source: &str, form: &str) -> Self {
            let id = self.sources.add(file, source);
            let start = source.find(form).expect("the source holds the form");
            let span = Span::new(id, start..start + form.len());
            self.fragments.push(Fragment::Spanned(
                span,
                vec![Fragment::Text(rust.to_string())],
            ));
            self
        }

        fn table(&self) -> String {
            let mut writer = RustWriter::default();
            writer.write(&self.fragments);
            let (code, span_map) = writer.finish();
            PanicSpanTable::new(&code, &self.sources).line_of(&span_map)
        }

        fn line(files: &str, symbols: &[u8]) -> String {
            let encoded: String = symbols
                .iter()
                .map(|symbol| char::from(PanicSpanEncoding::FIRST_SYMBOL + symbol))
                .collect();
            format!(
                "impl crate::rt::PanicReport {{ const FILES: &'static [&'static str] = &[{files}]; const ENCODED: &'static str = r\"{encoded}\"; }}\n"
            )
        }
    }

    #[test]
    fn a_span_takes_one_symbol_per_small_number() {
        let fixture = TableFixture::new().writing("a / b", "main.knv", "x\n(/ a b)", "(/ a b)");
        assert_eq!(
            fixture.table(),
            TableFixture::line("\"main.knv\"", &[5, 0, 0, 1, 6, 0, 2, 1])
        );
    }

    #[test]
    fn a_large_number_continues_over_symbols() {
        let source = format!("{}(/ a b)", " ".repeat(33));
        let fixture = TableFixture::new().writing("a / b", "main.knv", &source, "(/ a b)");
        assert_eq!(
            fixture.table(),
            TableFixture::line("\"main.knv\"", &[5, 0, 0, 1, 6, 0, 1, 34, 1])
        );
    }

    #[test]
    fn a_rust_column_counts_characters_and_a_source_column_bytes() {
        let fixture = TableFixture::new().writing("\"é\"", "main.knv", "\"é\" (str a)", "(str a)");
        assert_eq!(
            fixture.table(),
            TableFixture::line("\"main.knv\"", &[4, 0, 0, 1, 4, 0, 1, 6])
        );
    }

    #[test]
    fn spans_of_one_file_share_its_name() {
        let mut fixture = TableFixture::new()
            .writing("a();\n", "main.knv", "(a)", "(a)")
            .writing("b()", "shapes.knv", "(b)", "(b)");
        let first = fixture.fragments[0].clone();
        fixture.fragments.push(first);
        assert_eq!(
            fixture.table(),
            TableFixture::line(
                "\"main.knv\", \"shapes.knv\"",
                &[
                    [4, 1, 1, 1, 1, 0, 1, 1],
                    [4, 0, 0, 1, 4, 1, 1, 1],
                    [4, 1, 1, 4, 1, 0, 1, 1],
                ]
                .concat()
            )
        );
    }
}
