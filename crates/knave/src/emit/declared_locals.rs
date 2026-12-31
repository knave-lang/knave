use crate::core::BindingId;

#[derive(Clone, Default)]
pub struct DeclaredLocals {
    bindings: Vec<BindingId>,
}

impl DeclaredLocals {
    pub fn declare(&mut self, binding: BindingId) {
        self.bindings.push(binding);
    }

    pub fn include(&self, binding: BindingId) -> bool {
        self.bindings.contains(&binding)
    }

    pub fn count(&self) -> usize {
        self.bindings.len()
    }

    pub fn keep_first(&mut self, count: usize) {
        self.bindings.truncate(count);
    }
}

#[cfg(test)]
mod tests {
    use super::DeclaredLocals;
    use crate::core::BindingId;

    #[test]
    fn includes_only_the_locals_it_keeps() {
        let (outer, inner) = (BindingId::from_index(1), BindingId::from_index(2));
        let mut declared = DeclaredLocals::default();
        declared.declare(outer);
        let count = declared.count();
        declared.declare(inner);
        assert!(declared.include(inner));
        declared.keep_first(count);
        assert!(declared.include(outer));
        assert!(!declared.include(inner));
    }
}
