const FACTS_PER_WORD: usize = u64::BITS as usize;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactRow {
    words: Vec<u64>,
}

impl FactRow {
    pub fn sized(facts: usize) -> Self {
        Self {
            words: vec![0; facts.div_ceil(FACTS_PER_WORD)],
        }
    }

    pub fn contains(&self, fact: usize) -> bool {
        self.words
            .get(fact / FACTS_PER_WORD)
            .is_some_and(|word| word & Self::bit(fact) != 0)
    }

    pub fn set(&mut self, fact: usize) {
        self.words[fact / FACTS_PER_WORD] |= Self::bit(fact);
    }

    pub fn absorb(&mut self, other: &Self) -> bool {
        let mut grew = false;
        for (word, fact) in self.words.iter_mut().zip(&other.words) {
            let joined = *word | fact;
            grew |= joined != *word;
            *word = joined;
        }
        grew
    }

    pub fn leave_out(&mut self, other: &Self) {
        for (word, left_out) in self.words.iter_mut().zip(&other.words) {
            *word &= !left_out;
        }
    }

    fn bit(fact: usize) -> u64 {
        1 << (fact % FACTS_PER_WORD)
    }
}

#[cfg(test)]
mod tests {
    use super::FactRow;

    #[test]
    fn a_row_absorbs_facts_and_reports_growth_only_once() {
        let mut row = FactRow::sized(130);
        let mut facts = FactRow::sized(130);
        facts.set(129);
        assert!(row.absorb(&facts));
        assert!(!row.absorb(&facts));
        assert!(row.contains(129));
        assert!(!row.contains(3));
        assert!(!row.contains(500));
    }

    #[test]
    fn a_row_leaves_out_only_the_facts_of_another() {
        let mut row = FactRow::sized(70);
        row.set(1);
        row.set(65);
        let mut left_out = FactRow::sized(70);
        left_out.set(65);
        left_out.set(3);
        row.leave_out(&left_out);
        assert!(row.contains(1));
        assert!(!row.contains(65));
        assert!(!row.contains(3));
    }
}
