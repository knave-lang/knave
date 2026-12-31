use super::witness::Witness;
use crate::types::patterns::coverage::Constructor;

#[derive(Clone, Default)]
pub(super) struct MissingCases {
    shown: Vec<Vec<Witness>>,
    count: usize,
}

impl FromIterator<MissingCases> for MissingCases {
    fn from_iter<Parts: IntoIterator<Item = MissingCases>>(parts: Parts) -> Self {
        let mut joined = Self::default();
        for part in parts {
            joined.append(part);
        }
        joined
    }
}

impl MissingCases {
    pub(super) const SHOWN_LIMIT: usize = 3;

    pub(super) fn single(row: Vec<Witness>) -> Self {
        Self {
            shown: vec![row],
            count: 1,
        }
    }

    pub(super) fn shown(&self) -> &[Vec<Witness>] {
        &self.shown
    }

    pub(super) fn count(&self) -> usize {
        self.count
    }

    pub(super) fn prefixed(&self, head: &Witness) -> Self {
        self.with_rows(|row| Self::row_headed_by(head.clone(), row))
    }

    pub(super) fn built_by(&self, constructor: &Constructor) -> Self {
        self.with_rows(|row| {
            let (arguments, rest) = row.split_at(constructor.arity());
            Self::row_headed_by(Witness::built_by(constructor, arguments), rest)
        })
    }

    fn row_headed_by(head: Witness, rest: &[Witness]) -> Vec<Witness> {
        let mut row = Vec::with_capacity(rest.len() + 1);
        row.push(head);
        row.extend_from_slice(rest);
        row
    }

    fn with_rows(&self, rewrite: impl Fn(&[Witness]) -> Vec<Witness>) -> Self {
        Self {
            shown: self.shown.iter().map(|row| rewrite(row)).collect(),
            count: self.count,
        }
    }

    fn append(&mut self, other: MissingCases) {
        let room = Self::SHOWN_LIMIT - self.shown.len();
        self.shown.extend(other.shown.into_iter().take(room));
        self.count = self.count.saturating_add(other.count);
    }
}

#[cfg(test)]
mod tests {
    use super::MissingCases;

    #[test]
    fn joined_cases_show_no_more_than_the_limit_and_count_all() {
        let joined: MissingCases = (0..MissingCases::SHOWN_LIMIT + 2)
            .map(|_| MissingCases::single(Vec::new()))
            .collect();
        assert_eq!(joined.shown().len(), MissingCases::SHOWN_LIMIT);
        assert_eq!(joined.count(), MissingCases::SHOWN_LIMIT + 2);
    }
}
