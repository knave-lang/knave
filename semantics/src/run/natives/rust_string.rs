use std::str::Chars;

pub struct RustString<'t> {
    pub text: String,
    pub after: Option<&'t str>,
}

impl<'t> RustString<'t> {
    pub const QUOTE: char = '"';
    const ESCAPE: char = '\\';
    const HEXADECIMAL: u32 = 16;
    const CONTROLS: [(char, char); 4] = [('n', '\n'), ('r', '\r'), ('t', '\t'), ('0', '\0')];

    pub fn read(code: &'t str) -> Option<Self> {
        let mut characters = code.chars();
        let mut text = String::new();
        while let Some(character) = characters.next() {
            match character {
                Self::QUOTE => {
                    let after = Some(characters.as_str());
                    return Some(Self { text, after });
                }
                Self::ESCAPE => text.push(Self::escaped(&mut characters)?),
                plain => text.push(plain),
            }
        }
        Some(Self { text, after: None })
    }

    fn escaped(characters: &mut Chars<'_>) -> Option<char> {
        match characters.next()? {
            'u' => Self::code_point(characters),
            quoted @ (Self::QUOTE | Self::ESCAPE) => Some(quoted),
            name => (Self::CONTROLS.iter())
                .find(|(control, _)| *control == name)
                .map(|(_, character)| *character),
        }
    }

    fn code_point(characters: &mut Chars<'_>) -> Option<char> {
        let (digits, rest) = (characters.as_str().strip_prefix('{')?).split_once('}')?;
        *characters = rest.chars();
        char::from_u32(u32::from_str_radix(digits, Self::HEXADECIMAL).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::RustString;

    #[test]
    fn a_string_ends_at_its_quote_with_each_escape_undone() {
        let string = RustString::read(r#"{\n\r\t\0\\\"\u{1b}é}".len()"#).expect("a Rust string");
        assert_eq!(string.text, "{\n\r\t\0\\\"\u{1b}é}");
        assert_eq!(string.after, Some(".len()"));
    }

    #[test]
    fn a_string_without_its_quote_does_not_end() {
        let string = RustString::read("open").expect("a part of a Rust string");
        assert_eq!((string.text.as_str(), string.after), ("open", None));
    }

    #[test]
    fn an_escape_that_rust_does_not_have_is_refused() {
        for code in [r"\q", r"\", r"\u1b", r"\u{1b", r"\u{110000}", r"\u{zz}"] {
            assert!(RustString::read(code).is_none(), "{code}");
        }
    }
}
