use std::path::{Path, PathBuf};

use clap::Args;

use super::body_probe::BodyProbe;

#[derive(Args)]
pub struct LintArguments {
    #[arg(help = "A file or a directory to lint [default: every file of the project]")]
    path: Option<PathBuf>,
    #[arg(long, hide = true)]
    skip_body_probe: bool,
}

impl LintArguments {
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn body_probe(&self) -> BodyProbe {
        if self.skip_body_probe {
            BodyProbe::Skip
        } else {
            BodyProbe::Run
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::{Args, Command, FromArgMatches};

    use super::LintArguments;
    use crate::cli::body_probe::BodyProbe;

    struct ParsedLint;

    impl ParsedLint {
        fn probe(arguments: &[&str]) -> BodyProbe {
            let command = LintArguments::augment_args(Command::new("lint").no_binary_name(true));
            let matches = command
                .try_get_matches_from(arguments)
                .expect("the arguments parse");
            LintArguments::from_arg_matches(&matches)
                .expect("the arguments fit")
                .body_probe()
        }
    }

    #[test]
    fn the_probe_runs_unless_the_flag_skips_it() {
        assert!(matches!(ParsedLint::probe(&[]), BodyProbe::Run));
        assert!(matches!(
            ParsedLint::probe(&["--skip-body-probe"]),
            BodyProbe::Skip
        ));
    }
}
