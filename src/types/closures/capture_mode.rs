#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureMode {
    #[default]
    ByUse,
    ByMove,
    ByEnclosingMove,
}

impl CaptureMode {
    pub fn keyword(self) -> &'static str {
        match self {
            Self::ByMove => "move ",
            Self::ByUse | Self::ByEnclosingMove => "",
        }
    }

    pub fn left_to_the_enclosing_closure(self) -> Self {
        match self {
            Self::ByUse => Self::ByUse,
            Self::ByMove | Self::ByEnclosingMove => Self::ByEnclosingMove,
        }
    }
}
