use super::lexeme::Lexeme;
use super::piece::Piece;
use super::placeholder_order::PlaceholderOrder;
use super::template::ParsedTemplate;
use super::template_lexer::TemplateLexer;

pub(super) struct TemplateTemporaries;

impl TemplateTemporaries {
    const BLOCK: Lexeme<'static> = Lexeme::Symbol('{');
    const CLOSURE_BAR: Lexeme<'static> = Lexeme::Symbol('|');
    const MACRO_MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const MACRO_OPENERS: [Lexeme<'static>; 2] = [Lexeme::Symbol('('), Lexeme::Symbol('[')];
    const MACROS_THAT_KEEP_THEM: [&'static str; 8] = [
        "eprint", "eprintln", "format", "print", "println", "vec", "write", "writeln",
    ];

    pub(super) fn last_in(text: &str) -> bool {
        ParsedTemplate::parse(text).is_ok_and(|parsed| {
            Self::are_written_once_in_order(&parsed) && Self::are_kept_by(&Self::code_of(&parsed))
        })
    }

    fn are_written_once_in_order(parsed: &ParsedTemplate) -> bool {
        let places_them = parsed.placeholders().next().is_some() || parsed.is_path();
        places_them && !PlaceholderOrder::of(parsed).repeats_or_reorders_arguments()
    }

    fn code_of(parsed: &ParsedTemplate) -> Vec<Lexeme<'_>> {
        let mut lexer = TemplateLexer::default();
        (parsed.pieces().iter())
            .flat_map(|piece| match piece {
                Piece::Literal(literal) => lexer.lex(literal),
                _ => Vec::new(),
            })
            .collect()
    }

    fn are_kept_by(code: &[Lexeme]) -> bool {
        !code.contains(&Self::BLOCK)
            && !code.contains(&Self::CLOSURE_BAR)
            && !code.windows(3).any(Self::calls_another_macro)
    }

    fn calls_another_macro(code: &[Lexeme]) -> bool {
        matches!(code, [Lexeme::Word(name), mark, opener]
            if *mark == Self::MACRO_MARK
                && Self::MACRO_OPENERS.contains(opener)
                && !Self::MACROS_THAT_KEEP_THEM.contains(name))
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
