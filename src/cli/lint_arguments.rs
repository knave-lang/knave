use std::path::{Path, PathBuf};

use clap::Args;

use super::probe_mode::ProbeMode;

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

    pub fn probe_mode(&self) -> ProbeMode {
        if self.skip_body_probe {
            ProbeMode::Skip
        } else {
            ProbeMode::Run
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::{Args, Command, FromArgMatches};

    use super::LintArguments;
    use crate::cli::probe_mode::ProbeMode;

    struct ParsedLint;

    impl ParsedLint {
        fn probe_mode(arguments: &[&str]) -> ProbeMode {
            let command = LintArguments::augment_args(Command::new("lint").no_binary_name(true));
            let matches = command
                .try_get_matches_from(arguments)
                .expect("the arguments parse");
            LintArguments::from_arg_matches(&matches)
                .expect("the arguments fit")
                .probe_mode()
        }
    }

    #[test]
    fn the_probe_runs_unless_the_flag_skips_it() {
        assert!(matches!(ParsedLint::probe_mode(&[]), ProbeMode::Run));
        assert!(matches!(
            ParsedLint::probe_mode(&["--skip-body-probe"]),
            ProbeMode::Skip
        ));
    }
}
