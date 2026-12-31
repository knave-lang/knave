#[derive(Clone)]
pub enum OuterReference {
    Elided { layers: usize },
    Named(String),
}

impl OuterReference {
    pub fn show(&self) -> String {
        match self {
            Self::Elided { .. } => String::new(),
            Self::Named(lifetime) => format!("{lifetime} "),
        }
    }

    pub fn entered(&self) -> Option<Self> {
        match self {
            Self::Elided { layers } if *layers > 1 => Some(Self::Elided { layers: layers - 1 }),
            Self::Elided { .. } | Self::Named(_) => None,
        }
    }
}
