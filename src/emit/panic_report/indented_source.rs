pub struct IndentedSource;

impl IndentedSource {
    const INDENTATION: usize = 8;
    const NEWLINE: u8 = b'\n';

    pub const fn length_of(source: &str) -> usize {
        let source = source.as_bytes();
        let mut length = source.len();
        let mut index = 0;
        while index < source.len() {
            if Self::starts_a_written_line(source, index) {
                length += Self::INDENTATION;
            }
            index += 1;
        }
        length
    }

    pub const fn of<const LENGTH: usize>(source: &str) -> [u8; LENGTH] {
        let source = source.as_bytes();
        let mut indented = [b' '; LENGTH];
        let mut length = 0;
        let mut index = 0;
        while index < source.len() {
            if Self::starts_a_written_line(source, index) {
                length += Self::INDENTATION;
            }
            indented[length] = source[index];
            length += 1;
            index += 1;
        }
        indented
    }

    const fn starts_a_written_line(source: &[u8], index: usize) -> bool {
        source[index] != Self::NEWLINE && (index == 0 || source[index - 1] == Self::NEWLINE)
    }
}

#[cfg(test)]
mod tests {
    use super::IndentedSource;

    const SOURCE: &str = "fn a() {\n    b()\n}\n\nc\n";
    const LENGTH: usize = IndentedSource::length_of(SOURCE);

    #[test]
    fn every_line_but_an_empty_one_is_indented() {
        let indented: [u8; LENGTH] = IndentedSource::of(SOURCE);
        assert_eq!(
            std::str::from_utf8(&indented),
            Ok("        fn a() {\n            b()\n        }\n\n        c\n")
        );
    }

    #[test]
    fn the_length_counts_the_indentation_of_each_written_line() {
        assert_eq!(IndentedSource::length_of("a\n\nb"), "a\n\nb".len() + 16);
    }
}
