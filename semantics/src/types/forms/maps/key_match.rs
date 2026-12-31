use crate::types::ty::Type;

pub(in crate::types::forms) struct KeyMatch {
    pub(in crate::types::forms) key: Type,
    pub(in crate::types::forms) query: Type,
}

impl KeyMatch {
    pub(in crate::types::forms) fn parts(&self) -> Vec<Self> {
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
