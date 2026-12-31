pub(crate) struct SplicedList<T> {
    own: Vec<T>,
    adopted: Vec<T>,
    first_adopted: Option<usize>,
}

enum Place {
    Own(usize),
    Adopted(usize),
}

impl<T> Default for SplicedList<T> {
    fn default() -> Self {
        Self {
            own: Vec::new(),
            adopted: Vec::new(),
            first_adopted: None,
        }
    }
}

impl<T> SplicedList<T> {
    pub(crate) fn adopt(&mut self, block: Vec<T>) {
        assert!(
            self.first_adopted.is_none(),
            "a spliced list adopts one block"
        );
        self.first_adopted = Some(self.own.len());
        self.adopted = block;
    }

    pub(crate) fn push(&mut self, item: T) {
        self.own.push(item);
    }

    pub(crate) fn len(&self) -> usize {
        self.own.len() + self.adopted.len()
    }

    pub(crate) fn get(&self, index: usize) -> &T {
        match self.place(index) {
            Place::Own(position) => &self.own[position],
            Place::Adopted(position) => &self.adopted[position],
        }
    }

    pub(crate) fn get_mut(&mut self, index: usize) -> &mut T {
        match self.place(index) {
            Place::Own(position) => &mut self.own[position],
            Place::Adopted(position) => &mut self.adopted[position],
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        let (before, after) = self.own.split_at(self.first_adopted());
        before.iter().chain(&self.adopted).chain(after)
    }

    pub(crate) fn into_vec(mut self) -> Vec<T> {
        let after = self.own.split_off(self.first_adopted());
        self.own.extend(self.adopted);
        self.own.extend(after);
        self.own
    }

    fn first_adopted(&self) -> usize {
        self.first_adopted.unwrap_or(self.own.len())
    }

    fn place(&self, index: usize) -> Place {
        let first_adopted = self.first_adopted();
        let Some(past_first) = index.checked_sub(first_adopted) else {
            return Place::Own(index);
        };
        match past_first.checked_sub(self.adopted.len()) {
            None => Place::Adopted(past_first),
            Some(past_adopted) => Place::Own(first_adopted + past_adopted),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SplicedList;

    struct SplicedFixture;

    impl SplicedFixture {
        fn spliced() -> SplicedList<&'static str> {
            let mut list = SplicedList::default();
            list.push("entry");
            list.adopt(vec!["prelude", "prelude/text"]);
            list.push("program/geometry");
            list
        }
    }

    #[test]
    fn an_index_counts_the_adopted_block_in_place() {
        let list = SplicedFixture::spliced();
        let read: Vec<&str> = (0..list.len()).map(|index| *list.get(index)).collect();
        assert_eq!(
            read,
            ["entry", "prelude", "prelude/text", "program/geometry"]
        );
    }

    #[test]
    fn iteration_follows_the_indices() {
        let list = SplicedFixture::spliced();
        let iterated: Vec<&str> = list.iter().copied().collect();
        assert_eq!(
            iterated,
            (0..list.len())
                .map(|index| *list.get(index))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_change_through_an_index_lands_on_that_item() {
        let mut list = SplicedFixture::spliced();
        *list.get_mut(2) = "changed";
        *list.get_mut(3) = "after";
        assert_eq!(list.into_vec(), ["entry", "prelude", "changed", "after"]);
    }

    #[test]
    #[should_panic(expected = "a spliced list adopts one block")]
    fn a_second_block_stops_the_adoption() {
        let mut list = SplicedFixture::spliced();
        list.adopt(vec!["again"]);
    }

    #[test]
    #[should_panic(expected = "a spliced list adopts one block")]
    fn a_block_after_an_empty_block_stops_the_adoption() {
        let mut list = SplicedList::default();
        list.adopt(Vec::new());
        list.adopt(vec!["again"]);
    }
}
