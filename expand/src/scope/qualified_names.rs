use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{Namespace, QualifiedName};

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct QualifiedNames {
    by_last_segment: FxHashMap<(Rc<str>, Namespace), Vec<Rc<str>>>,
}

impl QualifiedNames {
    pub(super) fn record(&mut self, (name, namespace): &(Rc<str>, Namespace)) {
        if let Some(last_segment) = QualifiedName::new(name).last_segment() {
            let names = self
                .by_last_segment
                .entry((last_segment.into(), *namespace))
                .or_default();
            if !names.contains(name) {
                names.push(Rc::clone(name));
            }
        }
    }

    pub(super) fn record_saved(&mut self, name: &str, namespace: Namespace) {
        if QualifiedName::new(name).last_segment().is_some() {
            self.record(&(Rc::from(name), namespace));
        }
    }

    pub(super) fn ending_in(&self, last_segment: Rc<str>, namespace: Namespace) -> &[Rc<str>] {
        self.by_last_segment
            .get(&(last_segment, namespace))
            .map_or(&[], Vec::as_slice)
    }
}
