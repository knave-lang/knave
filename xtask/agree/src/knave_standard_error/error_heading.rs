use knave_expand::diagnostic::{CodeStage, DiagnosticCode};

pub struct ErrorHeading {
    code: Option<DiagnosticCode>,
}

impl ErrorHeading {
    const ERROR: &'static str = "error";

    pub fn read(line: &str) -> Option<Self> {
        let rest = line.strip_prefix(Self::ERROR)?;
        let code = match rest.strip_prefix('[') {
            Some(bracketed) => Some(Self::code_before_bracket(bracketed)?),
            None if rest.starts_with(':') => None,
            None => return None,
        };
        Some(Self { code })
    }

    fn code_before_bracket(bracketed: &str) -> Option<DiagnosticCode> {
        let (code, _) = bracketed.split_once(']')?;
        Some(DiagnosticCode::from_text(code.to_string()))
    }

    pub fn refuses_the_program(&self) -> bool {
        !(self.code.as_ref()).is_some_and(|code| CodeStage::LINTS.contains(code))
    }

    pub fn code(&self) -> Option<&DiagnosticCode> {
        self.code.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::ErrorHeading;

    struct HeadingFixture;

    impl HeadingFixture {
        fn read(line: &str) -> ErrorHeading {
            ErrorHeading::read(line).expect("the line is an error heading")
        }

        fn code_of(line: &str) -> Option<String> {
            let heading = Self::read(line);
            heading.code().map(|code| code.as_str().to_string())
        }
    }

    #[test]
    fn a_heading_with_a_code_refuses_the_program() {
        let line = "error[L0501]: use of moved value `v`";
        assert_eq!(HeadingFixture::code_of(line).as_deref(), Some("L0501"));
        assert!(HeadingFixture::read(line).refuses_the_program());
    }

    #[test]
    fn a_heading_without_a_code_refuses_the_program() {
        let line = "error: cannot read `main.knv`";
        assert_eq!(HeadingFixture::code_of(line), None);
        assert!(HeadingFixture::read(line).refuses_the_program());
    }

    #[test]
    fn a_heading_of_a_denied_lint_refuses_no_program() {
        let line = "error[L0801]: `w` is never read";
        assert_eq!(HeadingFixture::code_of(line).as_deref(), Some("L0801"));
        assert!(!HeadingFixture::read(line).refuses_the_program());
    }

    #[test]
    fn a_line_that_is_no_error_heading_is_not_read() {
        for line in [
            "errors were found",
            "error in the program",
            "error[L0501",
            "warning[L0801]: `w` is never read",
            "",
        ] {
            assert!(ErrorHeading::read(line).is_none(), "{line}");
        }
    }
}
