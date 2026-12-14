use std::ops::RangeInclusive;

use super::saved_words::{SavedWords, SavedWordsBuilder};
use super::tagged_text::TaggedText;

#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct SavedLengths {
    #[serde(borrow)]
    rows: &'static [u8],
}

impl SavedLengths {
    pub(super) fn positions_within(
        self,
        tag: u32,
        lengths: RangeInclusive<usize>,
    ) -> impl Iterator<Item = usize> {
        let start = self.first_row_from([tag, Self::word(*lengths.start())]);
        let end = self.first_row_from([tag, Self::word(lengths.end().saturating_add(1))]);
        (start..end).map(move |row| {
            let [_, _, position] = self.rows().row(row);
            position as usize
        })
    }

    fn first_row_from(&self, key: [u32; 2]) -> usize {
        let (mut low, mut high) = (0, self.rows().rows());
        while low < high {
            let middle = low + (high - low) / 2;
            let [tag, length, _] = self.rows().row(middle);
            if [tag, length] < key {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    fn word(length: usize) -> u32 {
        u32::try_from(length).unwrap_or(u32::MAX)
    }

    fn rows(&self) -> SavedWords<3> {
        SavedWords::new(self.rows)
    }
}

#[derive(Default)]
pub(super) struct SavedLengthsBuilder {
    rows: Vec<[usize; 3]>,
}

impl SavedLengthsBuilder {
    pub(super) fn add(&mut self, key: TaggedText<'_>) {
        let position = self.rows.len();
        let length = key.text().chars().count();
        self.rows.push([key.tag() as usize, length, position]);
    }
}

impl serde::Serialize for SavedLengthsBuilder {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut sorted = self.rows.clone();
        sorted.sort_unstable();
        let mut words = SavedWordsBuilder::<3>::default();
        sorted.into_iter().for_each(|row| words.push(row));
        words.serialize(serializer)
    }
}

#[cfg(test)]
mod tests {
    use std::ops::RangeInclusive;

    use super::{SavedLengths, SavedLengthsBuilder};
    use crate::scope::tagged_text::TaggedText;

    struct LengthsFixture;

    impl LengthsFixture {
        const VALUE: u32 = 0;
        const TYPE: u32 = 1;

        fn saved(keys: &[(&str, u32)]) -> SavedLengths {
            let mut builder = SavedLengthsBuilder::default();
            for (text, tag) in keys {
                builder.add(TaggedText::new(text, *tag));
            }
            let bytes = postcard::to_allocvec(&builder).expect("the lengths save");
            postcard::from_bytes(bytes.leak()).expect("the lengths load")
        }

        fn positions(
            lengths: &SavedLengths,
            tag: u32,
            within: RangeInclusive<usize>,
        ) -> Vec<usize> {
            let mut positions: Vec<usize> = lengths.positions_within(tag, within).collect();
            positions.sort_unstable();
            positions
        }
    }

    #[test]
    fn a_length_range_finds_the_positions_of_those_lengths_only() {
        let lengths = LengthsFixture::saved(&[
            ("filter", LengthsFixture::VALUE),
            ("map", LengthsFixture::VALUE),
            ("fold", LengthsFixture::VALUE),
        ]);
        assert_eq!(
            LengthsFixture::positions(&lengths, LengthsFixture::VALUE, 3..=4),
            [1, 2]
        );
    }

    #[test]
    fn a_length_range_finds_its_tag_only() {
        let lengths = LengthsFixture::saved(&[
            ("str", LengthsFixture::TYPE),
            ("map", LengthsFixture::VALUE),
        ]);
        assert_eq!(
            LengthsFixture::positions(&lengths, LengthsFixture::TYPE, 0..=9),
            [0]
        );
    }

    #[test]
    fn a_length_counts_characters_not_bytes() {
        let lengths = LengthsFixture::saved(&[("été", LengthsFixture::VALUE)]);
        assert_eq!(
            LengthsFixture::positions(&lengths, LengthsFixture::VALUE, 3..=3),
            [0]
        );
    }

    #[test]
    fn an_unbounded_range_finds_every_longer_name() {
        let lengths = LengthsFixture::saved(&[("map", LengthsFixture::VALUE)]);
        assert_eq!(
            LengthsFixture::positions(&lengths, LengthsFixture::VALUE, 1..=usize::MAX),
            [0]
        );
    }

    #[test]
    fn an_empty_table_finds_nothing() {
        let lengths = LengthsFixture::saved(&[]);
        assert!(LengthsFixture::positions(&lengths, LengthsFixture::VALUE, 0..=9).is_empty());
    }
}
