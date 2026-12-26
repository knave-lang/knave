use super::converted_argument::ConvertedArgument;
use super::fragment::{Code, Fragment};
use crate::core::Conversion;
use crate::types::{AccessPath, AccessStep};

pub(super) struct ItemStore<'p> {
    path: &'p AccessPath,
    keys: Vec<Code>,
}

impl<'p> ItemStore<'p> {
    pub(super) fn new(path: &'p AccessPath, keys: Vec<Code>) -> Self {
        Self { path, keys }
    }

    pub(super) fn of(&self, item: Code) -> Vec<Fragment> {
        let mut store = Vec::new();
        for (step, key) in self.path.with_keys(&self.keys) {
            match (step, key) {
                (AccessStep::Index, Some(key)) => store.extend(Self::index(key)),
                (AccessStep::MapKey, Some(key)) => {
                    store.extend(Self::insertion(key, item));
                    return store;
                }
                (AccessStep::Field(_, label), _) => {
                    store.push(Fragment::Text(format!(".{}", label.rust_name())));
                }
                (_, None) => unreachable!("an index or a map key step has a key"),
            }
        }
        store.extend(Self::enclosed(" = ", item, ";"));
        store
    }

    fn index(key: &Code) -> Vec<Fragment> {
        let index = ConvertedArgument::new(Conversion::Index).code(key);
        Self::enclosed("[", index, "]")
    }

    fn insertion(key: &Code, item: Code) -> Vec<Fragment> {
        let mut insertion = Self::enclosed(".insert(", key.clone(), ", ");
        insertion.extend(Self::enclosed("", item, ");"));
        insertion
    }

    fn enclosed(open: &str, code: Code, close: &str) -> Vec<Fragment> {
        let mut enclosed = vec![Fragment::Text(open.to_string())];
        enclosed.extend(code.fragments);
        enclosed.push(Fragment::Text(close.to_string()));
        enclosed
    }
}
