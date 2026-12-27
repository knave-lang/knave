use crate::core::BindingId;

#[derive(Default)]
pub struct OpenLocals {
    bindings: Vec<BindingId>,
}

impl OpenLocals {
    pub fn open(&mut self, local: BindingId) {
        self.bindings.push(local);
    }

    pub fn close(&mut self, locals: &[BindingId]) {
        self.bindings.retain(|open| !locals.contains(open));
    }

    pub fn bindings(&self) -> &[BindingId] {
        &self.bindings
    }
}

#[cfg(test)]
mod tests {
    use super::OpenLocals;
    use crate::core::BindingId;

    #[test]
    fn a_local_is_open_until_its_scope_closes() {
        let [first, second, third] = [0, 1, 2].map(BindingId::from_index);
        let mut locals = OpenLocals::default();
        for local in [first, second, third] {
            locals.open(local);
        }
        locals.close(&[first, third]);
        assert_eq!(locals.bindings(), [second]);
    }
}
