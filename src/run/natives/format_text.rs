use std::fmt::{self, Write};

use super::show::Shown;
use crate::core::PrimitiveType;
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
    rest: &'t str,
    braces: Braces,
    text: FormatText,
}

struct Braces {
    open: &'static str,
    close: &'static str,
}

impl FormatText {
    const TO_STRING: &'static str = ".to_string()";

    pub fn of_macro(template: &str, name: &str) -> Option<Self> {
        let written = template
            .strip_prefix(name)?
            .strip_prefix("!(")?
            .strip_suffix(')')?;
        if written.is_empty() {
            return Some(Self::default());
        }
        let (text, arguments) = FormatTextReader::new(written, Braces::OF_FORMAT).read()?;
        (arguments == text.written_arguments()).then_some(text)
    }

    pub fn of_string_literal(template: &str) -> Option<Self> {
        let (text, conversion) = FormatTextReader::new(template, Braces::OF_STRING).read()?;
        let converts = ["", Self::TO_STRING].contains(&conversion);
        (converts && text.argument_count() == 0).then_some(text)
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

    fn written_arguments(&self) -> String {
        (self.styles().enumerate())
            .map(|(position, style)| style.written(position))
            .collect()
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

    fn written(self, position: usize) -> String {
        match self {
            Self::Displayed => format!(", {{&{position}}}"),
            Self::Shown => format!(", crate::rt::Shown({{{position}}})"),
        }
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

impl Braces {
    const OF_FORMAT: Self = Self {
        open: "{{{{",
        close: "}}}}",
    };
    const OF_STRING: Self = Self {
        open: "{{",
        close: "}}",
    };
}

impl<'t> FormatTextReader<'t> {
    const QUOTE: char = '"';
    const ESCAPE: char = '\\';
    const SHOWN_PLACEHOLDER: &'static str = "{{}}";
    const HEXADECIMAL: u32 = 16;
    const CONTROLS: [(char, char); 4] = [('n', '\n'), ('r', '\r'), ('t', '\t'), ('0', '\0')];

    fn new(written: &'t str, braces: Braces) -> Self {
        Self {
            rest: written,
            braces,
            text: FormatText::default(),
        }
    }

    fn read(mut self) -> Option<(FormatText, &'t str)> {
        self.rest = self.rest.strip_prefix(Self::QUOTE)?;
        while !self.takes(&Self::QUOTE.to_string()) {
            self.read_piece()?;
        }
        Some((self.text, self.rest))
    }

    fn read_piece(&mut self) -> Option<()> {
        let displayed = format!("{{format {}}}", self.text.argument_count());
        if self.takes(self.braces.open) {
            self.text.push_literal('{');
        } else if self.takes(self.braces.close) {
            self.text.push_literal('}');
        } else if self.takes(Self::SHOWN_PLACEHOLDER) {
            self.push_argument(FormatStyle::Shown);
        } else if self.takes(&displayed) {
            self.push_argument(FormatStyle::Displayed);
        } else {
            let character = self.character()?;
            self.text.push_literal(character);
        }
        Some(())
    }

    fn takes(&mut self, token: &str) -> bool {
        let after = self.rest.strip_prefix(token);
        self.rest = after.unwrap_or(self.rest);
        after.is_some()
    }

    fn push_argument(&mut self, style: FormatStyle) {
        self.text.pieces.push(FormatPiece::Argument(style));
    }

    fn character(&mut self) -> Option<char> {
        match self.next()? {
            Self::ESCAPE => self.escaped(),
            '{' | '}' => None,
            plain => Some(plain),
        }
    }

    fn next(&mut self) -> Option<char> {
        let mut characters = self.rest.chars();
        let next = characters.next()?;
        self.rest = characters.as_str();
        Some(next)
    }

    fn escaped(&mut self) -> Option<char> {
        match self.next()? {
            'u' => self.code_point(),
            quoted @ (Self::QUOTE | Self::ESCAPE) => Some(quoted),
            name => (Self::CONTROLS.iter())
                .find(|(control, _)| *control == name)
                .map(|(_, character)| *character),
        }
    }

    fn code_point(&mut self) -> Option<char> {
        let (digits, rest) = (self.rest.strip_prefix("{{")?).split_once("}}")?;
        self.rest = rest;
        char::from_u32(u32::from_str_radix(digits, Self::HEXADECIMAL).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::FormatText;
    use crate::core::PrimitiveType;
    use crate::run::value::Value;

    struct FormatFixture;

    impl FormatFixture {
        fn literal(template: &str) -> Option<String> {
            FormatText::of_string_literal(template).map(|text| text.filled(&[]))
        }

        fn printed(template: &str, arguments: &[Value]) -> Option<String> {
            FormatText::of_macro(template, "println").map(|text| text.filled(arguments))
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
    fn each_kind_of_value_prints_as_rust_prints_it() {
        let displayed = r#"println!("{format 0}", {&0})"#;
        let shown = r#"println!("{{}}", crate::rt::Shown({0}))"#;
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
            FormatText::of_macro(template, "println")
                .is_some_and(|text| text.prints(&[PrimitiveType::Unit]))
        };
        assert!(prints(r#"println!("{{}}", crate::rt::Shown({0}))"#));
        assert!(!prints(r#"println!("{format 0}", {&0})"#));
    }

    #[test]
    fn a_format_text_undoes_each_escape() {
        assert_eq!(
            FormatFixture::printed(r#"println!("{{{{\n\r\t\0\\\"\u{{1b}}é}}}}")"#, &[]).as_deref(),
            Some("{\n\r\t\0\\\"\u{1b}é}")
        );
        assert_eq!(
            FormatFixture::printed("println!()", &[]).as_deref(),
            Some("")
        );
    }

    #[test]
    fn a_string_literal_undoes_the_braces_of_the_template_alone() {
        assert_eq!(
            FormatFixture::literal(r#""{{x}}".to_string()"#).as_deref(),
            Some("{x}")
        );
    }

    #[test]
    fn a_template_of_another_shape_is_no_format_text() {
        let refused = [
            r#"print!("a")"#,
            r#"println!("a""#,
            r#"println!("a)"#,
            r#"println!("{0}", {&0})"#,
            r#"println!("}")"#,
            r#"println!("{format 1}", {&1})"#,
            r#"println!("{format 0}", {0})"#,
            r#"println!("\q")"#,
            r#"println!("\u{{110000}}")"#,
            r#"println!("\u{{zz}}")"#,
            r#"println!("\u1b")"#,
        ];
        for template in refused {
            assert_eq!(
                FormatText::of_macro(template, "println"),
                None,
                "{template}"
            );
        }
        for template in [r#""a".into()"#, r#""{format 0}".to_string()"#, "a"] {
            assert_eq!(FormatText::of_string_literal(template), None, "{template}");
        }
    }
}
