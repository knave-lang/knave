use crate::core::{ParsedTemplate, TemplateExpression};

pub(super) struct VectorItems;

impl VectorItems {
    const MACRO: &'static str = "vec!";
    const COUNT_SEPARATOR: char = ';';

    pub(super) fn of_template(template: &str) -> Option<Vec<usize>> {
        let listed = ParsedTemplate::parse(&Self::listing(template)?).ok()?;
        let operation = listed.operation();
        match operation.expression() {
            Ok(TemplateExpression::Array(items)) => {
                (items.iter().map(TemplateExpression::placeholder)).collect()
            }
            _ => None,
        }
    }

    fn listing(template: &str) -> Option<String> {
        let listing = template.strip_prefix(Self::MACRO)?;
        Some(match listing.split_once(Self::COUNT_SEPARATOR) {
            Some((repeated, _)) => format!("{repeated}]"),
            None => listing.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::VectorItems;

    #[test]
    fn a_list_of_placeholders_gives_their_positions() {
        for (template, positions) in [
            ("vec![{0}, {1}]", vec![0, 1]),
            ("vec![{0}; 2]", vec![0]),
            ("vec![]", vec![]),
        ] {
            assert_eq!(
                VectorItems::of_template(template),
                Some(positions),
                "{template}"
            );
        }
    }

    #[test]
    fn another_text_gives_no_positions() {
        for template in ["vec![{0}.abs()]", "[{0}]", "vec![{0}", "dbg!({0})"] {
            assert_eq!(VectorItems::of_template(template), None, "{template}");
        }
    }
}
