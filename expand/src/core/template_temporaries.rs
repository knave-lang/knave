use super::placeholder_order::PlaceholderOrder;
use super::template::ParsedTemplate;
use super::template_code::TemplateCode;

pub(super) struct TemplateTemporaries;

impl TemplateTemporaries {
    pub(super) fn last_in(text: &str) -> bool {
        ParsedTemplate::parse(text).is_ok_and(|parsed| {
            Self::are_written_once_in_order(&parsed)
                && TemplateCode::of(&parsed).keeps_each_argument()
        })
    }

    fn are_written_once_in_order(parsed: &ParsedTemplate) -> bool {
        let places_them = parsed.placeholders().next().is_some() || parsed.is_path();
        places_them && !PlaceholderOrder::of(parsed).repeats_or_reorders_arguments()
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateTemporaries;

    #[test]
    fn a_text_that_places_each_argument_in_one_expression_keeps_them() {
        for text in [
            "{0}.get({1})",
            "println!(\"{{}} | {{}}\", {0}, {1})",
            "vec![{0}]",
            "{0} != ({1})",
            "{0}.len() as i64 != {1}",
            "{0}.len() as i64 + ({1})",
            "std::convert::identity",
        ] {
            assert!(TemplateTemporaries::last_in(text), "{text}");
        }
    }

    #[test]
    fn a_text_that_can_drop_an_argument_early_keeps_none() {
        for text in [
            "{{ let a = {0}; a.len() }}",
            "{0}.map(|x| {1})",
            "measured!({0})",
            "measured![{0}]",
            "{0}.max({0})",
            "{1}.max({0})",
            "@map-update",
            "{0",
        ] {
            assert!(!TemplateTemporaries::last_in(text), "{text}");
        }
    }
}
