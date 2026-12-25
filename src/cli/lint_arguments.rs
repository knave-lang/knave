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
