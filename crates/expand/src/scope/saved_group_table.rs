use super::name_entries::NameEntries;
use super::saved_words::SavedWords;

#[derive(Clone, Copy)]
pub(super) struct SavedGroupTable {
    rows: SavedWords<{ Self::ROW_WIDTH }>,
    entries: &'static [u8],
}

impl SavedGroupTable {
    pub(super) const ROW_WIDTH: usize = 3;

    pub(super) fn new(rows: &'static [u8], entries: &'static [u8]) -> Self {
        Self {
            rows: SavedWords::new(rows),
            entries,
        }
    }

    pub(super) fn anchor_word(&self, row: usize) -> u32 {
        let [anchor, ..] = self.rows.row(row);
        anchor
    }

    pub(super) fn decode(&self, row: usize) -> NameEntries {
        let [_, start, end] = self.rows.row(row);
        postcard::from_bytes(&self.entries[start as usize..end as usize])
            .expect("a saved name entry decodes")
    }
}
