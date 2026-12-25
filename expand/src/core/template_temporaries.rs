use super::lexeme::Lexeme;
use super::placeholder_order::PlaceholderOrder;
use super::template::ParsedTemplate;
use super::template_code::TemplateCode;

pub(super) struct TemplateTemporaries;

impl TemplateTemporaries {
    const BLOCK: Lexeme<'static> = Lexeme::Symbol('{');
    const CLOSURE_BAR: Lexeme<'static> = Lexeme::Symbol('|');

    pub(super) fn last_in(text: &str) -> bool {
        ParsedTemplate::parse(text).is_ok_and(|parsed| {
            Self::are_written_once_in_order(&parsed)
                && Self::are_kept_by(&TemplateCode::of(&parsed))
        })
    }

    fn are_written_once_in_order(parsed: &ParsedTemplate) -> bool {
        let places_them = parsed.placeholders().next().is_some() || parsed.is_path();
        places_them && !PlaceholderOrder::of(parsed).repeats_or_reorders_arguments()
    }

    fn are_kept_by(code: &TemplateCode) -> bool {
        !code.contains(Self::BLOCK)
            && !code.contains(Self::CLOSURE_BAR)
            && !code.calls_another_macro()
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
