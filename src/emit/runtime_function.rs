pub struct RuntimeFunction;

impl RuntimeFunction {
    const DECLARATION: &'static [u8] = b"pub fn ";

    pub const fn first_name_in(source: &'static str) -> &'static str {
        let (_, rest) = source.split_at(Self::name_start(source.as_bytes()));
        let (name, _) = rest.split_at(Self::identifier_length(rest.as_bytes()));
        name
    }

    const fn name_start(source: &[u8]) -> usize {
        let mut start = 0;
        while !Self::declares_at(source, start) {
            assert!(
                start < source.len(),
                "the runtime source declares a public function"
            );
            start += 1;
        }
        start + Self::DECLARATION.len()
    }

    const fn declares_at(source: &[u8], start: usize) -> bool {
        let mut offset = 0;
        while offset < Self::DECLARATION.len() {
            let position = start + offset;
            if position >= source.len() || source[position] != Self::DECLARATION[offset] {
                return false;
            }
            offset += 1;
        }
        true
    }

    const fn identifier_length(text: &[u8]) -> usize {
        let mut length = 0;
        while length < text.len() && Self::is_identifier_byte(text[length]) {
            length += 1;
        }
        length
    }

    const fn is_identifier_byte(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_that_of_the_first_public_function() {
        let source = "#[cfg(unix)]\nfn hidden() {}\npub fn first_call() {}\npub fn second() {}";
        assert_eq!(RuntimeFunction::first_name_in(source), "first_call");
    }

    #[test]
    fn the_name_ends_at_its_generic_parameters() {
        let source = "pub fn convert<To, From>(value: From) -> To {}";
        assert_eq!(RuntimeFunction::first_name_in(source), "convert");
    }

    #[test]
    fn a_name_may_end_the_source() {
        assert_eq!(RuntimeFunction::first_name_in("pub fn last"), "last");
    }

    #[test]
    #[should_panic(expected = "declares a public function")]
    fn a_source_without_a_public_function_has_no_name() {
        RuntimeFunction::first_name_in("fn private() {}");
    }
}
