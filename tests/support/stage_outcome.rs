use knave::emit::EmittedCrate;

pub enum StageOutcome {
    Reported(String),
    Emitted(EmittedCrate),
}

impl StageOutcome {
    pub fn report(&self) -> &str {
        match self {
            Self::Reported(report) => report,
            Self::Emitted(emitted) => &emitted.code,
        }
    }
}
