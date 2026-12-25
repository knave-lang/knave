use std::cell::RefCell;
use std::ops::Range;

use rustc_hash::FxHashMap;

use super::slots::SourceSlots;
use super::{
    EmbeddedSources, LineStarts, SourceFile, SourceId, SourceLocations, SourceName,
    SourceNumbering, TextPosition,
};

#[derive(Default)]
pub struct SourceMap {
    slots: SourceSlots,
    line_starts: RefCell<FxHashMap<SourceId, LineStarts>>,
    numbering: SourceNumbering,
}

impl From<SourceNumbering> for SourceMap {
    fn from(numbering: SourceNumbering) -> Self {
        Self {
            numbering,
            ..Self::default()
        }
    }
}

impl SourceMap {
    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> SourceId {
        let id = self.next_id();
        let text: String = text.into();
        self.slots.push(SourceFile::new(id, name.into(), text))
    }

    pub fn add_folder(&mut self, name: impl Into<String>) -> SourceId {
        let id = self.next_id();
        let name = SourceName::of_folder(name.into());
        self.slots.push(SourceFile::new(id, name, ""))
    }

    pub fn add_embedded(&mut self, sources: Box<dyn EmbeddedSources>) {
        let first = self.next_id();
        self.slots.embed(first, sources);
    }

    pub fn add_inside(
        &mut self,
        enclosing: SourceId,
        position: TextPosition,
        text: &str,
    ) -> Option<SourceId> {
        let enclosing_text = self.file(enclosing).text();
        let start = position.offset_in(enclosing_text)?;
        let range = start..start + text.len();
        let holds_text = enclosing_text.get(range.clone()) == Some(text);
        holds_text.then(|| self.add_excerpt(enclosing, range))
    }

    pub fn next_id(&self) -> SourceId {
        self.numbering.id_at(self.slots.count())
    }

    pub fn file(&self, id: SourceId) -> &SourceFile {
        self.slots.file(id)
    }

    pub fn locations(&self) -> SourceLocations<'_> {
        SourceLocations::new(&self.slots, &self.line_starts)
    }

    fn add_excerpt(&mut self, enclosing: SourceId, range: Range<usize>) -> SourceId {
        let id = self.next_id();
        let excerpt = self.file(enclosing).excerpt(id, range);
        self.slots.push(excerpt)
    }
}

#[cfg(test)]
mod tests {
    use super::SourceMap;
    use crate::source::{SourceId, SourceKind, SourceNumbering, Span, TextPosition};

    struct InsideFixture {
        sources: SourceMap,
        enclosing: SourceId,
    }

    impl InsideFixture {
        const MODULE: &str = "geometry.knv";
        const TEXT: &str = "(defn area (w h) (* w h))\n(area 2 3)\n(area 4 5)\n";
        const SECOND_LINE: &str = "(area 2 3)";

        fn new() -> Self {
            let mut sources = SourceMap::default();
            let enclosing = sources.add(Self::MODULE, Self::TEXT);
            Self { sources, enclosing }
        }

        fn add(&mut self, position: TextPosition, text: &str) -> Option<SourceId> {
            self.sources.add_inside(self.enclosing, position, text)
        }

        fn second_line() -> TextPosition {
            TextPosition::new(2, 1)
        }
    }

    #[test]
    fn a_source_inside_another_starts_at_the_offset_of_its_position() {
        let mut fixture = InsideFixture::new();
        let inside = fixture
            .add(InsideFixture::second_line(), InsideFixture::SECOND_LINE)
            .expect("the text sits at that position");
        let file = fixture.sources.file(inside);
        let start = InsideFixture::TEXT
            .find(InsideFixture::SECOND_LINE)
            .expect("the text holds the line");
        assert_eq!(file.excerpt_range().start, start);
        assert_eq!(
            &file.text()[file.excerpt_range()],
            InsideFixture::SECOND_LINE
        );
        assert_eq!(file.text(), InsideFixture::TEXT);
        assert_eq!(file.name(), InsideFixture::MODULE);
    }

    #[test]
    fn a_source_inside_another_must_be_its_text_at_that_position() {
        let mut fixture = InsideFixture::new();
        assert_eq!(
            fixture.add(InsideFixture::second_line(), "(area 4 5)"),
            None
        );
    }

    #[test]
    fn a_source_inside_another_must_end_inside_its_text() {
        let mut fixture = InsideFixture::new();
        let past_the_end = format!("{}(", InsideFixture::TEXT);
        assert_eq!(fixture.add(TextPosition::new(1, 1), &past_the_end), None);
    }

    #[test]
    fn a_source_inside_another_needs_a_position_of_its_text() {
        let mut fixture = InsideFixture::new();
        assert_eq!(fixture.add(TextPosition::new(9, 1), ""), None);
    }

    #[test]
    fn a_map_keeps_the_line_starts_it_finds_a_position_with() {
        let fixture = InsideFixture::new();
        let second_line = InsideFixture::TEXT
            .find(InsideFixture::SECOND_LINE)
            .expect("the text holds the line");
        let span = Span::new(fixture.enclosing, second_line..second_line);
        assert!(fixture.sources.line_starts.borrow().is_empty());
        assert_eq!(
            fixture.sources.locations().start_of(span),
            InsideFixture::second_line()
        );
        assert!(
            fixture
                .sources
                .line_starts
                .borrow()
                .contains_key(&fixture.enclosing)
        );
    }

    #[test]
    fn a_location_names_the_file_and_the_start_position() {
        let fixture = InsideFixture::new();
        let second_line = InsideFixture::TEXT
            .find(InsideFixture::SECOND_LINE)
            .expect("the text holds the line");
        let span = Span::new(fixture.enclosing, second_line..second_line);
        assert_eq!(fixture.sources.locations().named(span), "geometry.knv:2:1");
    }

    #[test]
    fn only_an_added_folder_is_a_folder_and_it_holds_no_text() {
        let mut sources = SourceMap::default();
        let folder = sources.add_folder("src/");
        let file = sources.add("src/", "");
        assert_eq!(sources.file(folder).kind(), SourceKind::Folder);
        assert_eq!(sources.file(folder).text(), "");
        assert_eq!(sources.file(file).kind(), SourceKind::File);
    }

    #[test]
    fn a_map_set_apart_shares_no_id_with_another_map() {
        let id = SourceMap::default().add("geometry.knv", "(area 2 3)");
        let mut apart = SourceMap::from(SourceNumbering::set_apart());
        let first = apart.add("rules.knv", "(check)");
        let second = apart.add("more-rules.knv", "(check)");
        assert!(!id.is_set_apart());
        assert!(first.is_set_apart() && second.is_set_apart());
        assert_eq!(first.index(), id.index());
        assert_eq!(apart.file(second).name(), "more-rules.knv");
    }
}
