#[derive(Debug, PartialEq)]
pub struct RepeatedLimit {
    name: String,
    values: Vec<f64>,
}

impl RepeatedLimit {
    pub fn new(name: &str, values: &[f64]) -> Self {
        Self {
            name: name.to_string(),
            values: values.to_vec(),
        }
    }

    pub fn refusal(&self) -> String {
        format!(
            "{} is defined {} times, as {}. Define the limit once.",
            self.name,
            self.values.len(),
            self.listed_values()
        )
    }

    fn listed_values(&self) -> String {
        let values: Vec<String> = self.values.iter().map(f64::to_string).collect();
        values.join(" and ")
    }
}

#[cfg(test)]
mod tests {
    use super::RepeatedLimit;

    #[test]
    fn a_refusal_lists_each_value_and_offers_no_trailer() {
        assert_eq!(
            RepeatedLimit::new("MAXIMUM_CRAP", &[8.0, 9.5]).refusal(),
            "MAXIMUM_CRAP is defined 2 times, as 8 and 9.5. Define the limit once."
        );
    }
}
