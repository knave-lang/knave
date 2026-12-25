pub struct NumberedName;

impl NumberedName {
    const NUMBER_MARK: char = '_';

    pub fn of(name: &str, number: usize) -> String {
        format!("{name}{}{number}", Self::NUMBER_MARK)
    }

    pub fn may_replace(name: &str, text: &str) -> bool {
        let number =
            (text.strip_prefix(name)).and_then(|rest| rest.strip_prefix(Self::NUMBER_MARK));
        text == name || number.is_some_and(|number| number.parse::<usize>().is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::NumberedName;

    #[test]
    fn a_name_and_its_numbered_names_may_replace_it() {
        for text in ["year", &NumberedName::of("year", 2)] {
            assert!(NumberedName::may_replace("year", text), "{text}");
        }
    }

    #[test]
    fn another_name_never_replaces_it() {
        for text in ["year_", "year_end", "years", "year2", "month_2"] {
            assert!(!NumberedName::may_replace("year", text), "{text}");
        }
    }
}
