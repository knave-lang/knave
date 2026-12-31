mod format_macro;
mod format_string;
mod placed_text;

use std::collections::BTreeMap;

use self::format_macro::FormatMacro;
use self::placed_text::{PlacedText, PlacedUse};
use crate::core::Piece;

pub(in crate::emit::template) struct FormatArguments<'p> {
    pieces: &'p [Piece],
}

impl<'p> FormatArguments<'p> {
    pub(in crate::emit::template) fn new(pieces: &'p [Piece]) -> Self {
        Self { pieces }
    }

    pub(in crate::emit::template) fn formatted(&self) -> Vec<usize> {
        if self.calls_a_format_macro() {
            Self::displayed_at_every_use(&PlacedText::of(self.pieces))
        } else {
            Vec::new()
        }
    }

    fn calls_a_format_macro(&self) -> bool {
        self.pieces.iter().any(|piece| match piece {
            Piece::Literal(text) => FormatMacro::is_called_in(text),
            _ => false,
        })
    }

    fn displayed_at_every_use(text: &PlacedText) -> Vec<usize> {
        let mut displayed = BTreeMap::new();
        for placed in text.uses() {
            *displayed.entry(placed.argument).or_insert(true) &= Self::is_displayed(&placed);
        }
        displayed.retain(|_, at_every_use| *at_every_use);
        displayed.into_keys().collect()
    }

    fn is_displayed(placed: &PlacedUse<'_>) -> bool {
        placed.filled.as_ref().is_some_and(|start| {
            FormatMacro::called_at(start).is_some_and(|format_macro| format_macro.displays(start))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::FormatArguments;
    use crate::core::ParsedTemplate;

    struct FormatFixture;

    impl FormatFixture {
        fn formats_whole(text: &str, argument: usize) -> bool {
            let parsed = ParsedTemplate::parse(text).expect("a valid template");
            FormatArguments::new(parsed.pieces())
                .formatted()
                .contains(&argument)
        }
    }

    #[test]
    fn an_argument_after_the_format_string_is_formatted() {
        for text in [
            "println!(\"{{}}\", {0})",
            "format!(\"{{}} and {{}}\", {1}, {0})",
            "std::eprintln!(\"{{}}\", {0} )",
            "write!(out, \"{{}}\", {0})",
            "write!(out, \"{{}}{{}}\", ')', {0})",
            "assert!(ok, \"{{}}\", {0})",
            "panic!(\"a (paren\\\" {{}}\", {0})",
            "println!(\"{{}}\", {&0})",
            "println!(\"{{}}\", [1][0], {0})",
            "println!(\"{{}}\", f(1), {0})",
            "println!(\"{{x}}\", x = {0})",
            "assert_eq!(\"a\", b, \"{{}}\", {0})",
            "write!(f(')'), \"{{}}\", {0})",
            "println!(\"{{x}}\",x = {0})",
            "println!(\"{{:p}} {{}}\", 1, {0})",
            "println!(\"{{:.*}}\", 2, {0})",
            "println!(\"{{{{:p}}}} {{}}\", {0})",
            "println!(\"}}}}{{:p}} {{}}\", 1, {0})",
            "{{ f(\"{{}}\", 1); println!(\"{{:p}} {{}}\", 1, {0}) }}",
            "println! (\"{{}}\", {0})",
        ] {
            assert!(FormatFixture::formats_whole(text, 0), "{text}");
        }
    }

    #[test]
    fn an_argument_before_the_format_string_or_inside_an_expression_is_not() {
        for text in [
            "write!({0}, \"{{}}\", 1)",
            "assert!({0}, \"{{}}\", 1)",
            "println!(\"{{}}\", {0}.len())",
            "println!(\"{{}}\", f({0}))",
            "println!(\"{{}}\", [{0}])",
            "format!(\"{{}}\", vec![\"a\", {0}, 1])",
            "f(\"a\", {0})",
            "println!(\"{{}}\", {1}{0})",
            "println!(\"{{}}\", {0} {1})",
            "println!(\"{{}}\", {0}",
            "assert_eq!(\"a\", {0})",
            "assert_ne!(\"x\", {0}, \"{{}}\", 1)",
            "assert!(a == \"x\", {0})",
            "println!(\"{{}}\", x == {0})",
            "format!(\"{{}}\", g(')', \"x\", {0}))",
            "assert_eq!(a, b, 'c', {0})",
            "println!(\"{{:p}}\", {0})",
            "println!(\"{{}} {{:#p}}\", 1, {0})",
            "println!(\"{{0:p}}\", {0})",
            "println!(\"{{x:p}}\", x = {0})",
            "println!(\"{{:.*}} {{:p}}\", 2, 1.5, {0})",
            "println!(\"{{x:.*}} {{:p}}\", 2, {0}, x = 1.5)",
            "println!(\"{{2:.*}} {{:p}}\", 3, {0}, 1.5)",
            "println!(\"{{:p }}\", {0})",
            "println!(\"{{0 :p}}\", {0})",
            "println!(\"{{ :p}}\", {0})",
            "println!(\"{{:p}}\", x = {0})",
            "println!(\"{{:.*p}}\", 2, {0})",
            "println!(\"{{x}} {{:p}}\", {0}, x = 1)",
            "println!(\"{{{{ {{:p}}\", {0})",
            "println!(\"{{}}\", {to}{0})",
            "println!(\"{{}}\", \", {0},\")",
            "println!(\"{{}}\", = {0})",
            "vec!(\"a\", {0})",
            "println!(\"{{}}\", {0}); f({0})",
            "{0}",
        ] {
            assert!(!FormatFixture::formats_whole(text, 0), "{text}");
        }
    }

    #[test]
    fn an_argument_the_template_never_writes_is_not_formatted() {
        assert!(!FormatFixture::formats_whole("println!(\"{{}}\", {0})", 1));
    }
}
