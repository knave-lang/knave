use rustc_hash::FxHashMap;

use super::copying_use::CopyingUse;
use crate::core::BindingId;

#[derive(Clone, Debug, Default)]
pub struct InferredCopies {
    parameters: FxHashMap<BindingId, CopyingUse>,
}

impl InferredCopies {
    pub fn insert(&mut self, binding: BindingId, copying: CopyingUse) {
        self.parameters.entry(binding).or_insert(copying);
    }

    pub fn extend(&mut self, other: InferredCopies) {
        for (binding, copying) in other.parameters {
            self.insert(binding, copying);
        }
    }

    pub fn copying_use(&self, binding: BindingId) -> Option<CopyingUse> {
        self.parameters.get(&binding).copied()
    }

    pub fn include(&self, binding: BindingId) -> bool {
        self.parameters.contains_key(&binding)
    }

    pub fn include_all_of(&self, other: &Self) -> bool {
        (other.parameters.keys()).all(|binding| self.include(*binding))
    }

    pub fn is_empty(&self) -> bool {
        self.parameters.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{CopyingUse, InferredCopies};
    use crate::core::BindingId;
    use crate::source::{SourceId, Span};

    #[test]
    fn a_parameter_keeps_the_first_use_that_copies_it() {
        let parameter = BindingId::from_index(0);
        let second_use = CopyingUse::Again(Span::new(SourceId::new(0), 10..11));
        let third_use = CopyingUse::Again(Span::new(SourceId::new(0), 12..13));
        let mut copies = InferredCopies::default();
        copies.insert(parameter, second_use);
        copies.insert(parameter, third_use);
        assert_eq!(copies.copying_use(parameter), Some(second_use));
    }
}
