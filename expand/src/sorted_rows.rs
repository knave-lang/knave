use std::ops::Range;

pub(crate) struct SortedRows {
    rows: Range<usize>,
}

impl SortedRows {
    pub(crate) fn new(rows: Range<usize>) -> Self {
        Self { rows }
    }

    pub(crate) fn partition_point(self, is_before: impl Fn(usize) -> bool) -> usize {
        let Range {
            start: mut low,
            end: mut high,
        } = self.rows;
        while low < high {
            let middle = low.midpoint(high);
            if is_before(middle) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }
}

#[cfg(test)]
mod tests {
    use super::SortedRows;

    #[test]
    fn each_partition_point_of_a_range_is_found() {
        for first_after in 3..=8 {
            let found = SortedRows::new(3..8).partition_point(|row| row < first_after);
            assert_eq!(found, first_after);
        }
    }

    #[test]
    fn an_empty_range_ends_where_it_starts() {
        assert_eq!(SortedRows::new(4..4).partition_point(|_| true), 4);
    }
}
