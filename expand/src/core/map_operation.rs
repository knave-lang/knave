use super::PairPosition;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MapOperation {
    Get,
    Keys,
    Vals,
    Iter,
    Update,
    First,
    Second,
}

impl From<PairPosition> for MapOperation {
    fn from(position: PairPosition) -> Self {
        match position {
            PairPosition::First => Self::First,
            PairPosition::Second => Self::Second,
        }
    }
}

impl MapOperation {
    const KEYWORDS: [(Self, &'static str); 7] = [
        (Self::Get, "get"),
        (Self::Keys, "keys"),
        (Self::Vals, "vals"),
        (Self::Iter, "iter"),
        (Self::Update, "update"),
        (Self::First, "first"),
        (Self::Second, "second"),
    ];

    pub fn of(name: &str) -> Option<Self> {
        Self::KEYWORDS
            .iter()
            .find(|(_, keyword)| *keyword == name)
            .map(|(operation, _)| *operation)
    }

    pub fn keyword(self) -> &'static str {
        Self::KEYWORDS
            .iter()
            .find(|(operation, _)| *operation == self)
            .map(|(_, keyword)| *keyword)
            .expect("every map operation has a keyword")
    }
}

#[cfg(test)]
mod tests {
    use super::MapOperation;

    #[test]
    fn every_operation_name_round_trips() {
        assert_eq!(MapOperation::of("iter"), Some(MapOperation::Iter));
        assert_eq!(MapOperation::Iter.keyword(), "iter");
        assert_eq!(MapOperation::of("unknown"), None);
    }
}
