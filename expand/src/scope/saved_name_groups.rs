use std::cell::OnceCell;
use std::ops::Range;

use super::ScopeSet;
use super::entry_anchor::EntryAnchor;
use super::name_entries::NameEntries;
use super::saved_group_table::SavedGroupTable;

pub(super) struct SavedNameGroups {
    table: SavedGroupTable,
    rows: Range<usize>,
    decoded: Box<[OnceCell<NameEntries>]>,
}

impl SavedNameGroups {
    pub(super) fn new(table: SavedGroupTable, rows: Range<usize>) -> Self {
        Self {
            table,
            decoded: rows.clone().map(|_| OnceCell::new()).collect(),
            rows,
        }
    }

    pub(super) fn visit_seen_from<'g>(
        &'g self,
        scopes: &ScopeSet,
        visit: &mut impl FnMut(&'g NameEntries),
    ) {
        if !scopes.is_plain() {
            self.all().for_each(visit);
            return;
        }
        for anchor in EntryAnchor::seen_from_plain(scopes) {
            if let Some(row) = self.row_anchored(anchor) {
                visit(self.decoded(row));
            }
        }
    }

    pub(super) fn all(&self) -> impl Iterator<Item = &NameEntries> {
        self.rows.clone().map(|row| self.decoded(row))
    }

    #[cfg(test)]
    pub(super) fn decoded_count(&self) -> usize {
        self.decoded
            .iter()
            .filter(|group| group.get().is_some())
            .count()
    }

    fn row_anchored(&self, anchor: EntryAnchor) -> Option<usize> {
        let word = anchor.word();
        let row = self.first_row_at_or_after(word);
        (row < self.rows.end && self.table.anchor_word(row) == word).then_some(row)
    }

    fn first_row_at_or_after(&self, word: u32) -> usize {
        let (mut low, mut high) = (self.rows.start, self.rows.end);
        while low < high {
            let middle = low + (high - low) / 2;
            if self.table.anchor_word(middle) < word {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    fn decoded(&self, row: usize) -> &NameEntries {
        self.decoded[row - self.rows.start].get_or_init(|| self.table.decode(row))
    }
}
