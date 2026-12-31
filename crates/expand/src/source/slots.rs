use std::cell::OnceCell;

use super::{EmbeddedSources, SourceFile, SourceId};
use crate::spliced_list::SplicedList;

#[derive(Default)]
pub struct SourceSlots {
    files: SplicedList<OnceCell<SourceFile>>,
    embedded: Option<EmbeddedRange>,
}

struct EmbeddedRange {
    first: SourceId,
    sources: Box<dyn EmbeddedSources>,
}

impl SourceSlots {
    pub fn count(&self) -> usize {
        self.files.len()
    }

    pub fn push(&mut self, file: SourceFile) -> SourceId {
        let id = file.id();
        self.files.push(OnceCell::from(file));
        id
    }

    pub fn embed(&mut self, first: SourceId, sources: Box<dyn EmbeddedSources>) {
        assert!(
            self.embedded.is_none(),
            "a source map holds at most one embedded range"
        );
        let cells = (0..sources.count()).map(|_| OnceCell::new()).collect();
        self.files.adopt(cells);
        self.embedded = Some(EmbeddedRange { first, sources });
    }

    pub fn file(&self, id: SourceId) -> &SourceFile {
        self.files
            .get(id.index())
            .get_or_init(|| self.embedded_file(id))
    }

    fn embedded_file(&self, id: SourceId) -> SourceFile {
        let range = self
            .embedded
            .as_ref()
            .expect("a source without a file is an embedded one");
        let position = id.index() - range.first.index();
        SourceFile::new(
            id,
            range.sources.name(position),
            range.sources.text(position),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::SourceSlots;
    use crate::source::{EmbeddedSources, SourceFile, SourceId};

    struct TwoEmbeddedFiles;

    impl EmbeddedSources for TwoEmbeddedFiles {
        fn count(&self) -> usize {
            2
        }

        fn name(&self, position: usize) -> String {
            format!("embedded-{position}.knv")
        }

        fn text(&self, _position: usize) -> &'static str {
            "(embedded)"
        }
    }

    #[test]
    fn embedded_sources_fill_no_slot_until_a_file_is_read() {
        let mut slots = SourceSlots::default();
        let entry = SourceId::new(0);
        slots.push(SourceFile::new(
            entry,
            "geometry.knv".to_string(),
            "(area 2 3)",
        ));
        slots.embed(SourceId::new(1), Box::new(TwoEmbeddedFiles));
        assert!(slots.files.iter().skip(1).all(|slot| slot.get().is_none()));
        assert_eq!(slots.file(SourceId::new(2)).name(), "embedded-1.knv");
        assert!(slots.files.get(1).get().is_none());
    }

    #[test]
    #[should_panic(expected = "a source map holds at most one embedded range")]
    fn a_second_embedded_range_is_refused() {
        let mut slots = SourceSlots::default();
        slots.embed(SourceId::new(0), Box::new(TwoEmbeddedFiles));
        slots.embed(SourceId::new(2), Box::new(TwoEmbeddedFiles));
    }
}
