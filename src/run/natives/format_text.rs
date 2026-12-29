use std::fmt::{self, Write};

use super::rust_string::RustString;
use super::show::Shown;
use crate::core::{OwnedTextLiteral, ParsedTemplate, Piece, PrimitiveType};
use crate::run::value::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormatText {
    pieces: Vec<FormatPiece>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FormatStyle {
    Displayed,
    Shown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum FormatPiece {
    Literal(String),
    Argument(FormatStyle),
}

struct FormatTextReader<'t> {
    pieces: std::slice::Iter<'t, Piece>,
    text: FormatText,
}

impl FormatText {
    pub fn of_macro(template: &ParsedTemplate) -> Option<Self> {
        let text = FormatTextReader::new(template).read()?;
        let arguments = 0..text.argument_count();
        template.placeholders().eq(arguments).then_some(text)
    }

    pub fn of_string_literal(template: &ParsedTemplate) -> Option<Self> {
        let string =
            RustString::read(Self::literal_code(template)?.strip_prefix(RustString::QUOTE)?)?;
        (string.after == Some("")).then(|| Self {
            pieces: vec![FormatPiece::Literal(string.text)],
        })
    }

    fn literal_code(template: &ParsedTemplate) -> Option<&str> {
        match (OwnedTextLiteral::of(template), template.pieces()) {
            (Some(owned), _) => Some(owned.code()),
            (None, [Piece::Literal(viewed)]) => Some(viewed),
            _ => None,
        }
    }

    pub fn prints(&self, primitives: &[PrimitiveType]) -> bool {
        self.argument_count() == primitives.len()
            && (self.styles().zip(primitives)).all(|(style, primitive)| style.prints(*primitive))
    }

    pub fn filled(&self, arguments: &[Value]) -> String {
        let mut filled = String::new();
        let mut arguments = arguments.iter();
        for piece in &self.pieces {
            match piece {
                FormatPiece::Literal(text) => filled.push_str(text),
                FormatPiece::Argument(style) => {
                    let argument = (arguments.next())
                        .expect("linking gives a format text one argument for each placeholder");
                    style.write(argument, &mut filled);
                }
            }
        }
        filled
    }

    fn argument_count(&self) -> usize {
        self.styles().count()
    }

    fn styles(&self) -> impl Iterator<Item = FormatStyle> {
        self.pieces.iter().filter_map(|piece| match piece {
            FormatPiece::Literal(_) => None,
            FormatPiece::Argument(style) => Some(*style),
        })
    }

    fn push_literal(&mut self, character: char) {
        if let Some(FormatPiece::Literal(text)) = self.pieces.last_mut() {
            text.push(character);
        } else {
            self.pieces
                .push(FormatPiece::Literal(character.to_string()));
        }
    }
}

impl FormatStyle {
    fn prints(self, primitive: PrimitiveType) -> bool {
        self == Self::Shown || primitive != PrimitiveType::Unit
    }

    fn write(self, argument: &Value, filled: &mut String) {
        let written = match self {
            Self::Displayed => Self::display(argument, filled),
            Self::Shown => Self::show(argument, filled),
        };
        written.expect("a string takes any text");
    }

    fn display(argument: &Value, filled: &mut String) -> fmt::Result {
        match argument {
            Value::Bool(value) => write!(filled, "{value}"),
            Value::Integer(value, _) => write!(filled, "{value}"),
            Value::Single(value) => write!(filled, "{value}"),
            Value::Double(value) => write!(filled, "{value}"),
            Value::Text(text) => write!(filled, "{text}"),
            _ => unreachable!("linking gives a format text only values that print"),
        }
    }

    fn show(argument: &Value, filled: &mut String) -> fmt::Result {
        match argument {
            Value::Single(value) => write!(filled, "{}", Shown(value)),
            Value::Double(value) => write!(filled, "{}", Shown(value)),
            Value::Text(text) => write!(filled, "{}", Shown(&**text)),
            Value::Unit => write!(filled, "{}", Shown(&())),
            shown_as_displayed => Self::display(shown_as_displayed, filled),
        }
    }
}

impl<'t> FormatTextReader<'t> {
    const OPEN: char = '{';
    const CLOSE: char = '}';
    const CALL_OPENING: char = '(';

    fn new(template: &'t ParsedTemplate) -> Self {
        Self {
            pieces: template.pieces().iter(),
            text: FormatText::default(),
        }
    }

    fn read(mut self) -> Option<FormatText> {
        let Piece::Literal(opening) = self.pieces.next()? else {
            return None;
        };
        let Some((call, string)) = opening.split_once(RustString::QUOTE) else {
            return self.pieces.next().is_none().then_some(self.text);
        };
        if !call.ends_with(Self::CALL_OPENING) {
            return None;
        }
        self.read_format_string(string)?;
        Some(self.text)
    }

    fn read_format_string(&mut self, opening: &str) -> Option<()> {
        let mut closed = self.read_code(opening)?;
        while !closed {
            closed = self.read_piece()?;
        }
        Some(())
    }

    fn read_piece(&mut self) -> Option<bool> {
        match self.pieces.next()? {
            Piece::Literal(code) => self.read_code(code),
            Piece::FormatPlaceholder { index } if *index == self.text.argument_count() => {
                self.push_argument(FormatStyle::Displayed);
                Some(false)
            }
            _ => None,
        }
    }

    fn read_code(&mut self, code: &str) -> Option<bool> {
        let string = RustString::read(code)?;
        self.read_format(&string.text)?;
        Some(string.after.is_some())
    }

    fn read_format(&mut self, format: &str) -> Option<()> {
        let mut characters = format.chars();
        while let Some(character) = characters.next() {
            match character {
                Self::OPEN => self.read_opened(characters.next()?)?,
                Self::CLOSE if characters.next()? != Self::CLOSE => return None,
                literal => self.text.push_literal(literal),
            }
        }
        Some(())
    }

    fn read_opened(&mut self, next: char) -> Option<()> {
        match next {
            Self::OPEN => self.text.push_literal(Self::OPEN),
            Self::CLOSE => self.push_argument(FormatStyle::Shown),
            _ => return None,
        }
        Some(())
    }

    fn push_argument(&mut self, style: FormatStyle) {
        self.text.pieces.push(FormatPiece::Argument(style));
    }
}

#[cfg(test)]
mod tests {
    use super::FormatText;
    use crate::core::{ParsedTemplate, PrimitiveType};
    use crate::run::value::Value;

    struct FormatFixture;

    impl FormatFixture {
        fn parsed(template: &str) -> ParsedTemplate {
            ParsedTemplate::parse(template).expect("a valid template")
        }

        fn literal(template: &str) -> Option<String> {
            FormatText::of_string_literal(&Self::parsed(template)).map(|text| text.filled(&[]))
        }

        fn printed(template: &str, arguments: &[Value]) -> Option<String> {
            FormatText::of_macro(&Self::parsed(template)).map(|text| text.filled(arguments))
        }
    }

    #[test]
    fn a_format_text_fills_its_placeholders_in_order() {
        let arguments = [
            Value::Integer(7, PrimitiveType::I64),
            Value::Text("a\"b".into()),
            Value::Text("c".into()),
        ];
        assert_eq!(
            FormatFixture::printed(
                r#"println!("{format 0} {{}} {format 2}", {&0}, crate::rt::Shown({1}), {&2})"#,
                &arguments
            )
            .as_deref(),
            Some("7 \"a\\\"b\" c")
        );
    }

    #[test]
    fn a_shown_argument_may_stand_in_any_rust_code() {
        for argument in [
            "{0}",
            "{&0}",
            "Quoted::of({0}).text()",
            "crate::text::Printed({0})",
        ] {
            let template = format!(r#"println!("{{{{}}}}", {argument})"#);
            assert_eq!(
                FormatFixture::printed(&template, &[Value::Text("a".into())]).as_deref(),
                Some("\"a\""),
                "{template}"
            );
        }
    }

    #[test]
    fn arguments_that_do_not_stand_in_order_are_refused() {
        for arguments in ["{&1}, {&0}", "{&0}", "{&0}, {&0}", "{&0}, {&1}, {&2}"] {
            let template = format!(r#"println!("{{format 0}} {{{{}}}}", {arguments})"#);
            assert_eq!(
                FormatText::of_macro(&FormatFixture::parsed(&template)),
                None,
                "{template}"
            );
        }
    }

    #[test]
    fn each_kind_of_value_prints_as_rust_prints_it() {
        let displayed = r#"println!("{format 0}", {&0})"#;
        let shown = r#"println!("{{}}", {0})"#;
        let cases = [
            (displayed, Value::Bool(true), "true"),
            (displayed, Value::Single(1.0), "1"),
            (displayed, Value::Double(0.1), "0.1"),
            (displayed, Value::Text("t".into()), "t"),
            (shown, Value::Single(1.0), "1.0"),
            (shown, Value::Double(2.0), "2.0"),
            (shown, Value::Unit, "(do)"),
        ];
        for (template, value, expected) in cases {
            assert_eq!(
                FormatFixture::printed(template, &[value]).as_deref(),
                Some(expected)
            );
        }
    }

    #[test]
    fn a_unit_prints_only_as_a_shown_value() {
        let prints = |template| {
            FormatText::of_macro(&FormatFixture::parsed(template))
                .is_some_and(|text| text.prints(&[PrimitiveType::Unit]))
        };
        assert!(prints(r#"println!("{{}}", {0})"#));
        assert!(!prints(r#"println!("{format 0}", {&0})"#));
    }

    #[test]
    fn a_format_text_undoes_the_braces_and_the_escapes_of_rust() {
        assert_eq!(
            FormatFixture::printed(r#"println!("{{{{\n\u{{1b}}}}}}")"#, &[]).as_deref(),
            Some("{\n\u{1b}}")
        );
        assert_eq!(
            FormatFixture::printed(
                r#"println!("{{{{{format 0}}}}}", {&0})"#,
                &[Value::Bool(true)]
            )
            .as_deref(),
            Some("{true}")
        );
    }

    #[test]
    fn a_call_without_a_format_string_prints_no_text() {
        assert_eq!(
            FormatFixture::printed("println!()", &[]).as_deref(),
            Some("")
        );
    }

    #[test]
    fn an_owned_literal_and_a_viewed_literal_hold_the_same_text() {
        for template in [r#""{{x}}\n".to_string()"#, r#""{{x}}\n""#] {
            assert_eq!(
                FormatFixture::literal(template).as_deref(),
                Some("{x}\n"),
                "{template}"
            );
        }
    }

    #[test]
    fn a_template_of_another_shape_is_no_format_text() {
        let refused = [
            "",
            r#"{0}.print("a")"#,
            r#"println!({T}, "a")"#,
            r#"println!(r"a")"#,
            r#"println!("a)"#,
            r#"println!("{0}", {&0})"#,
            r#"println!("}}")"#,
            r#"println!("}}a")"#,
            r#"println!("{{")"#,
            r#"println!("{{:?}}", {0})"#,
            r#"println!("{format 1}", {&1})"#,
            r#"println!("\q")"#,
        ];
        for template in refused {
            let parsed = FormatFixture::parsed(template);
            assert_eq!(FormatText::of_macro(&parsed), None, "{template}");
        }
        for template in [r#""a".into()"#, r#""{format 0}".to_string()"#, "a", "\"a"] {
            assert_eq!(FormatFixture::literal(template), None, "{template}");
        }
    }
}
