use std::path::Path;

use knave_expand::diagnostic::DiagnosticCode;

use crate::verdict::{RejectingTool, Rejection, Verdict};

pub struct NeedlessTypeWarnings {
    functions: Vec<String>,
}

impl NeedlessTypeWarnings {
    const CODE: &str = "L0809";
    const WARNING: &str = "warning[";
    const QUOTE: char = '`';

    pub fn of(standard_error: &str) -> Self {
        let functions = standard_error
            .lines()
            .filter_map(Self::warned_function)
            .map(str::to_string)
            .collect();
        Self { functions }
    }

    fn warned_function(line: &str) -> Option<&str> {
        let title = line.strip_prefix(Self::WARNING)?.strip_prefix(Self::CODE)?;
        title.split(Self::QUOTE).nth(1)
    }

    pub fn verdict_on_withheld(&self, given: &Self, file: &Path) -> Verdict {
        let withheld: Vec<Rejection> = given
            .functions
            .iter()
            .filter(|function| !self.functions.contains(function))
            .map(|function| Self::withheld(function, file))
            .collect();
        if withheld.is_empty() {
            Verdict::Accepted
        } else {
            Verdict::Rejected(withheld)
        }
    }

    fn withheld(function: &str, file: &Path) -> Rejection {
        Rejection {
            tool: RejectingTool::Knave,
            code: Some(DiagnosticCode::from_text(Self::CODE.to_string())),
            file: file.to_path_buf(),
            span: 0..0,
            function: Some(function.to_string()),
            reached_from_main: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::NeedlessTypeWarnings;

    struct WarningsFixture;

    impl WarningsFixture {
        const TWICE: &str =
            "warning[L0809]: `twice` does not need its `type` declaration\n --> src/main.knv:1:1\n";
        const TWICE_AND_HALF: &str = "warning[L0801]: `x` is never read\nwarning[L0809]: `twice` does not need its `type` declaration\nwarning[L0809]: `half` does not need its `type` declaration\n";

        fn verdict(probed: &str, whole_trials: &str) -> String {
            NeedlessTypeWarnings::of(probed)
                .verdict_on_withheld(
                    &NeedlessTypeWarnings::of(whole_trials),
                    Path::new("src/main.knv"),
                )
                .to_string()
        }
    }

    #[test]
    fn cites_each_function_that_only_the_whole_trials_warn_about() {
        let verdict =
            WarningsFixture::verdict(WarningsFixture::TWICE, WarningsFixture::TWICE_AND_HALF);
        assert_eq!(verdict, "rejected: L0809 in `half`");
    }

    #[test]
    fn accepts_the_same_warnings() {
        let verdict = WarningsFixture::verdict(WarningsFixture::TWICE, WarningsFixture::TWICE);
        assert_eq!(verdict, "accepted");
    }
}
