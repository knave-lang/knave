use super::converted_argument::ConvertedArgument;
use super::fragment::{Code, Fragment};
use crate::core::Conversion;
use crate::types::{AccessPath, AccessStep};

pub(super) struct ItemStore {
    path: AccessPath<Code>,
}

impl ItemStore {
    pub(super) fn new(path: AccessPath<Code>) -> Self {
        Self { path }
    }

    pub(super) fn of(&self, item: Code) -> Vec<Fragment> {
        let mut store = Vec::new();
        for step in self.path.steps() {
            match step {
                AccessStep::Field(_, label) => {
                    store.push(Fragment::Text(format!(".{}", label.rust_name())));
                }
                AccessStep::Index(index) => store.extend(Self::index(index)),
                AccessStep::MapKey(key) => {
                    store.extend(Self::insertion(key, item));
                    return store;
                }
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
