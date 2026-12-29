use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::output_name::OutputName;

#[derive(Default)]
pub struct RecordedOutput {
    data_by_unit: BTreeMap<String, BTreeSet<String>>,
}

impl RecordedOutput {
    const SEPARATOR: &str = " ";

    pub fn parse(text: &str) -> Self {
        let mut output = Self::default();
        let mut writer = None;
        for name in text.split_whitespace() {
            if OutputName::is_unit(name) {
                output.add(name, []);
                writer = Some(name);
            } else if let Some(unit) = writer {
                output.add(unit, [name.to_string()]);
            }
        }
        output
    }

    pub fn add(&mut self, unit: &str, data: impl IntoIterator<Item = String>) {
        self.data_by_unit
            .entry(unit.to_string())
            .or_default()
            .extend(data);
    }

    pub fn add_missing_units_of(&mut self, other: &Self) {
        for (unit, data) in &other.data_by_unit {
            self.data_by_unit
                .entry(unit.clone())
                .or_insert_with(|| data.clone());
        }
    }

    pub fn holds_unit(&self, unit: &str) -> bool {
        self.data_by_unit.contains_key(unit)
    }

    pub fn data_of(&self, unit: &str) -> Option<&BTreeSet<String>> {
        self.data_by_unit.get(unit).filter(|data| !data.is_empty())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.data_by_unit
            .iter()
            .flat_map(|(unit, data)| [unit].into_iter().chain(data))
            .map(String::as_str)
    }
}

impl fmt::Display for RecordedOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.names().collect();
        formatter.write_str(&names.join(Self::SEPARATOR))
    }
}

#[cfg(test)]
mod tests {
    use super::RecordedOutput;

    #[test]
    fn each_data_name_belongs_to_the_unit_before_it() {
        let text = "aaaaaaaaaaaaaaaa zoo-1own bbbbbbbbbbbbbbbb answer-1own answer-2own";
        let output = RecordedOutput::parse(text);
        let data = output
            .data_of("bbbbbbbbbbbbbbbb")
            .expect("the unit has data");
        assert_eq!(
            *data,
            ["answer-1own", "answer-2own"].map(String::from).into()
        );
        assert_eq!(output.to_string(), text);
    }

    #[test]
    fn a_data_name_with_no_unit_before_it_is_left_out() {
        let output = RecordedOutput::parse("answer-1own aaaaaaaaaaaaaaaa");
        assert_eq!(output.to_string(), "aaaaaaaaaaaaaaaa");
        assert!(output.data_of("aaaaaaaaaaaaaaaa").is_none());
    }
}
