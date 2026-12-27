#[derive(Clone)]
pub enum OuterReference {
    Elided,
    Named(String),
}

impl OuterReference {
    pub fn show(&self) -> String {
        match self {
            Self::Elided => String::new(),
            Self::Named(lifetime) => format!("{lifetime} "),
        }
    }
}
