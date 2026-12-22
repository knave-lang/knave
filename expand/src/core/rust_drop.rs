#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RustDrop {
    #[default]
    Unstated,
    Nothing,
}

impl RustDrop {
    pub const CLAUSE: &'static str = "drop";
    const NOTHING_WORD: &'static str = "none";

    pub fn named(word: &str) -> Option<Self> {
        (word == Self::NOTHING_WORD).then_some(Self::Nothing)
    }

    pub fn clause(self) -> Option<String> {
        match self {
            Self::Unstated => None,
            Self::Nothing => Some(format!("({} {})", Self::CLAUSE, Self::NOTHING_WORD)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RustDrop;

    #[test]
    fn none_is_the_only_written_drop() {
        assert_eq!(RustDrop::named("none"), Some(RustDrop::Nothing));
        assert_eq!(RustDrop::named("all"), None);
    }

    #[test]
    fn only_a_stated_drop_is_written_back() {
        assert_eq!(RustDrop::Unstated.clause(), None);
        assert_eq!(RustDrop::Nothing.clause().as_deref(), Some("(drop none)"));
    }
}
