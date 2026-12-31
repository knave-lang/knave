use knave_expand::mangle::NameMangler;
use rustc_hash::{FxHashMap, FxHashSet};

use super::declared_locals::DeclaredLocals;
use crate::core::BindingId;

pub struct LocalNames {
    used: FxHashSet<String>,
    assigned: FxHashMap<BindingId, String>,
    declared: DeclaredLocals,
    scopes: Vec<Scope>,
}

struct Scope {
    names: Vec<String>,
    declared_before: usize,
}

impl LocalNames {
    const FIRST_SUFFIX: usize = 2;

    pub fn new(reserved: impl IntoIterator<Item = String>) -> Self {
        let names = reserved.into_iter();
        let (fewest, most) = names.size_hint();
        let mut used = FxHashSet::default();
        used.reserve(most.unwrap_or(fewest));
        used.extend(names);
        Self {
            used,
            assigned: FxHashMap::default(),
            declared: DeclaredLocals::default(),
            scopes: Vec::new(),
        }
    }

    pub fn enter(&mut self) {
        self.scopes.push(Scope {
            names: Vec::new(),
            declared_before: self.declared.count(),
        });
    }

    pub fn leave(&mut self) {
        if let Some(left) = self.scopes.pop() {
            for name in &left.names {
                self.used.remove(name);
            }
            self.declared.keep_first(left.declared_before);
        }
    }

    pub fn declared(&mut self) -> &mut DeclaredLocals {
        &mut self.declared
    }

    pub fn bind(&mut self, binding: BindingId, name: &str) -> String {
        let base = NameMangler::local(name);
        let mut candidate = base.clone();
        let mut suffix = Self::FIRST_SUFFIX;
        while self.used.contains(&candidate) {
            candidate = format!("{base}_{suffix}");
            suffix += 1;
        }
        self.used.insert(candidate.clone());
        if let Some(scope) = self.scopes.last_mut() {
            scope.names.push(candidate.clone());
        }
        self.assigned.insert(binding, candidate.clone());
        candidate
    }

    pub fn bind_exact(&mut self, binding: BindingId, name: &str) {
        self.used.insert(name.to_string());
        if let Some(scope) = self.scopes.last_mut() {
            scope.names.push(name.to_string());
        }
        self.assigned.insert(binding, name.to_string());
    }

    pub fn reuse(&mut self, binding: BindingId, existing: BindingId) {
        if let Some(name) = self.assigned.get(&existing).cloned() {
            self.assigned.insert(binding, name);
        }
    }

    pub fn temporary(&mut self, base: &str) -> String {
        let mut candidate = base.to_string();
        let mut suffix = Self::FIRST_SUFFIX;
        while self.used.contains(&candidate) {
            candidate = format!("{base}_{suffix}");
            suffix += 1;
        }
        self.used.insert(candidate.clone());
        if let Some(scope) = self.scopes.last_mut() {
            scope.names.push(candidate.clone());
        }
        candidate
    }

    pub fn get(&self, binding: BindingId) -> Option<&str> {
        self.assigned.get(&binding).map(String::as_str)
    }

    pub fn pairs(&self) -> impl Iterator<Item = (BindingId, &str)> {
        self.assigned
            .iter()
            .map(|(binding, name)| (*binding, name.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::LocalNames;
    use crate::core::BindingId;

    #[test]
    fn forgets_the_declarations_of_a_scope_that_it_leaves() {
        let (outer, inner) = (BindingId::from_index(1), BindingId::from_index(2));
        let mut locals = LocalNames::new([]);
        locals.declared().declare(outer);
        locals.enter();
        locals.declared().declare(inner);
        locals.leave();
        assert!(locals.declared().include(outer));
        assert!(!locals.declared().include(inner));
    }
}
