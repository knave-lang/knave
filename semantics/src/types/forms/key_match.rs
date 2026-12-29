use crate::types::ty::Type;

pub(super) struct KeyMatch {
    pub(super) key: Type,
    pub(super) query: Type,
}

impl KeyMatch {
    pub(super) fn parts(&self) -> Vec<Self> {
        if !self.key.shares_head_with(&self.query) {
            return Vec::new();
        }
        (self.key.parts().into_iter().zip(self.query.parts()))
            .map(|(key, query)| Self {
                key: key.clone(),
                query: query.clone(),
            })
            .collect()
    }
}
