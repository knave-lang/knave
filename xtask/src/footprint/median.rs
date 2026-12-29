pub struct Median;

impl Median {
    pub fn of(values: impl IntoIterator<Item = f64>) -> Option<f64> {
        let mut sorted: Vec<f64> = values.into_iter().collect();
        sorted.sort_by(f64::total_cmp);
        sorted.get(sorted.len() / 2).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_middle_value() {
        assert_eq!(Median::of([9.0, 1.0, 5.0]), Some(5.0));
    }

    #[test]
    fn no_value_has_no_median() {
        assert_eq!(Median::of([]), None);
    }
}
