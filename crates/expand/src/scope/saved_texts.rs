use super::saved_key::SavedKey;
use super::saved_words::{SavedWords, SavedWordsBuilder};
use super::text_slots::{TextSlots, TextSlotsBuilder};

#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct SavedTexts {
    #[serde(borrow)]
    slots: &'static [u8],
    #[serde(borrow)]
    rows: &'static [u8],
    #[serde(borrow)]
    texts: &'static [u8],
}

impl SavedTexts {
    pub(super) fn position<'a>(&self, key: impl SavedKey<'a>) -> Option<usize> {
        TextSlots::new(self.slots).find(key, |position| self.holds(position, key))
    }

    pub(super) fn text(&self, position: usize) -> &'static str {
        let [start, end, _] = self.rows().row(position);
        let text = &self.texts[start as usize..end as usize];
        std::str::from_utf8(text).expect("a saved text is text")
    }

    pub(super) fn tag(&self, position: usize) -> u32 {
        let [_, _, tag] = self.rows().row(position);
        tag
    }

    pub(super) fn count(&self) -> usize {
        self.rows().rows()
    }

    fn holds<'a>(&self, position: usize, key: impl SavedKey<'a>) -> bool {
        let key = key.tagged();
        let [start, end, tag] = self.rows().row(position);
        tag == key.tag() && &self.texts[start as usize..end as usize] == key.text().as_bytes()
    }

    fn rows(&self) -> SavedWords<3> {
        SavedWords::new(self.rows)
    }
}

pub(super) struct SavedTextsBuilder {
    slots: TextSlotsBuilder,
    rows: SavedWordsBuilder<3>,
    texts: Vec<u8>,
    count: usize,
}

impl SavedTextsBuilder {
    pub(super) fn for_count(count: usize) -> Self {
        Self {
            slots: TextSlotsBuilder::for_count(count),
            rows: SavedWordsBuilder::default(),
            texts: Vec::new(),
            count: 0,
        }
    }

    pub(super) fn add<'a>(&mut self, key: impl SavedKey<'a>) {
        let tagged = key.tagged();
        let start = self.texts.len();
        self.texts.extend(tagged.text().as_bytes());
        self.rows
            .push([start, self.texts.len(), tagged.tag() as usize]);
        self.slots.claim(key, self.count);
        self.count += 1;
    }
}

impl serde::Serialize for SavedTextsBuilder {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (&self.slots.words(), &self.rows, &self.texts).serialize(serializer)
    }
}
