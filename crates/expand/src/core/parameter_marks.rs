#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ParameterMark {
    Unsized,
    Yielded,
}

impl ParameterMark {
    const UNSIZED_WORD: &'static str = "unsized";
    const YIELDED_WORD: &'static str = "yielded";

    pub fn named(word: &str) -> Option<Self> {
        match word {
            Self::UNSIZED_WORD => Some(Self::Unsized),
            Self::YIELDED_WORD => Some(Self::Yielded),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Unsized => Self::UNSIZED_WORD,
            Self::Yielded => Self::YIELDED_WORD,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ParameterMarks {
    marked: Vec<(usize, ParameterMark)>,
}

impl ParameterMarks {
    pub fn add(&mut self, position: usize, mark: ParameterMark) {
        self.marked.push((position, mark));
    }

    pub fn at(&self, position: usize) -> Option<ParameterMark> {
        self.marked
            .iter()
            .find(|(marked, _)| *marked == position)
            .map(|(_, mark)| *mark)
    }

    pub fn yielded_position(&self) -> Option<usize> {
        self.marked
            .iter()
            .find(|(_, mark)| *mark == ParameterMark::Yielded)
            .map(|(position, _)| *position)
    }
}

#[cfg(test)]
mod tests {
    use super::{ParameterMark, ParameterMarks};

    #[test]
    fn each_mark_reads_back_from_its_word() {
        for mark in [ParameterMark::Unsized, ParameterMark::Yielded] {
            assert_eq!(ParameterMark::named(mark.word()), Some(mark));
        }
        assert_eq!(ParameterMark::named("yielding"), None);
    }

    #[test]
    fn marks_answer_by_position() {
        let mut marks = ParameterMarks::default();
        marks.add(0, ParameterMark::Unsized);
        assert_eq!(marks.yielded_position(), None);
        marks.add(2, ParameterMark::Yielded);
        assert_eq!(marks.at(0), Some(ParameterMark::Unsized));
        assert_eq!(marks.at(1), None);
        assert_eq!(marks.yielded_position(), Some(2));
    }
}
