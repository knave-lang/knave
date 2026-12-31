pub(super) struct BoundedEdits {
    target: Vec<char>,
    candidate: Vec<char>,
    limit: usize,
    rows: EditRows,
}

impl BoundedEdits {
    pub(super) fn new(target: &str, limit: usize) -> Self {
        Self {
            target: target.chars().collect(),
            candidate: Vec::new(),
            limit,
            rows: EditRows::default(),
        }
    }

    pub(super) fn distance(&mut self, candidate: &str) -> Option<usize> {
        self.candidate.clear();
        self.candidate.extend(candidate.chars());
        self.rows.reset(self.candidate.len());
        for row in 1..=self.target.len() {
            self.fill(row);
            if self.rows.current_floor > self.limit {
                return None;
            }
        }
        let distance = self.rows.current[self.candidate.len()];
        (distance <= self.limit).then_some(distance)
    }

    fn fill(&mut self, row: usize) {
        self.rows.start(row);
        let mut floor = self.final_floor(row, 0, row);
        for column in 1..=self.candidate.len() {
            let cost = self.cheapest_edit(row, column);
            self.rows.current[column] = cost;
            floor = floor.min(self.final_floor(row, column, cost));
        }
        self.rows.current_floor = floor;
    }

    fn final_floor(&self, row: usize, column: usize, cost: usize) -> usize {
        let target_left = self.target.len() - row;
        let candidate_left = self.candidate.len() - column;
        cost + target_left.abs_diff(candidate_left)
    }

    fn cheapest_edit(&self, row: usize, column: usize) -> usize {
        let (target, candidate, rows) = (&self.target, &self.candidate, &self.rows);
        let substitution =
            rows.previous[column - 1] + usize::from(target[row - 1] != candidate[column - 1]);
        let deletion = rows.previous[column] + 1;
        let insertion = rows.current[column - 1] + 1;
        let best = substitution.min(deletion).min(insertion);
        let is_transposition = row > 1
            && column > 1
            && target[row - 1] == candidate[column - 2]
            && target[row - 2] == candidate[column - 1];
        if is_transposition {
            best.min(rows.two_back[column - 2] + 1)
        } else {
            best
        }
    }
}

#[derive(Default)]
struct EditRows {
    two_back: Vec<usize>,
    previous: Vec<usize>,
    current: Vec<usize>,
    current_floor: usize,
}

impl EditRows {
    fn reset(&mut self, width: usize) {
        self.two_back.clear();
        self.two_back.resize(width + 1, 0);
        self.previous.clear();
        self.previous.resize(width + 1, 0);
        self.current.clear();
        self.current.extend(0..=width);
        self.current_floor = 0;
    }

    fn start(&mut self, row: usize) {
        std::mem::swap(&mut self.two_back, &mut self.previous);
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current[0] = row;
    }
}

#[cfg(test)]
mod tests {
    use super::BoundedEdits;

    #[test]
    fn a_distance_within_the_limit_is_exact() {
        let mut edits = BoundedEdits::new("kitten", 3);
        assert_eq!(edits.distance("sitting"), Some(3));
        assert_eq!(edits.distance("kitten"), Some(0));
    }

    #[test]
    fn a_distance_past_the_limit_is_none() {
        let mut edits = BoundedEdits::new("kitten", 2);
        assert_eq!(edits.distance("sitting"), None);
        assert_eq!(edits.distance("zzzzzzzzzz"), None);
    }

    #[test]
    fn a_name_longer_than_the_limit_is_past_it_from_an_empty_target() {
        let mut edits = BoundedEdits::new("", 1);
        assert_eq!(edits.distance("a"), Some(1));
        assert_eq!(edits.distance("ab"), None);
    }

    #[test]
    fn swapped_letters_count_as_one_edit() {
        let mut edits = BoundedEdits::new("widht", 1);
        assert_eq!(edits.distance("width"), Some(1));
    }

    #[test]
    fn a_length_gap_past_the_limit_is_none() {
        let mut edits = BoundedEdits::new("map", 1);
        assert_eq!(edits.distance("mapping"), None);
    }

    #[test]
    fn a_far_prefix_followed_by_a_match_is_past_the_limit() {
        let mut edits = BoundedEdits::new("abcdef", 2);
        assert_eq!(edits.distance("xyzdef"), None);
    }
}
