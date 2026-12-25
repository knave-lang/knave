use clap::ValueEnum;

#[derive(Clone, Copy, ValueEnum)]
pub enum Reference {
    #[value(help = "The base commit, whose counts the checks compare")]
    Base,
    #[value(help = "The accepted baseline, whose counts no check compares, so no trailer matters")]
    AcceptedBaseline,
}

impl Reference {
    pub fn introduce(self, findings: &str) -> String {
        match self {
            Self::Base => format!("{findings}:"),
            Self::AcceptedBaseline => format!(
                "{findings}. The check does not compare counts with the accepted baseline, so \
                 this list does not fail it:"
            ),
        }
    }
}
