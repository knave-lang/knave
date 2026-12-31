pub struct Median;

impl Median {
    pub fn of(values: impl IntoIterator<Item = f64>) -> Option<f64> {
        let mut sorted: Vec<f64> = values.into_iter().collect();
        sorted.sort_by(f64::total_cmp);
        let upper_middle = *sorted.get(sorted.len() / 2)?;
        let lower_middle = sorted[(sorted.len() - 1) / 2];
        Some(f64::midpoint(lower_middle, upper_middle))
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
    fn averages_the_two_middle_values_of_an_even_count() {
        assert_eq!(Median::of([9.0, 1.0, 5.0, 2.0]), Some(3.5));
    }

    #[test]
    fn no_value_has_no_median() {
        assert_eq!(Median::of([]), None);
    }
}
