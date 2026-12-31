use std::sync::LazyLock;

use crate::expand::{SavedPrelude, SavedRules};
use crate::project::ProjectVocabulary;
use crate::run::MacroInterpreter;

pub struct BuiltPrelude;

impl BuiltPrelude {
    pub fn rules() -> SavedRules {
        SavedPrelude::rules(Self::saved()).expect("the saved lint rules load")
    }

    pub fn project_vocabulary() -> ProjectVocabulary {
        SavedPrelude::project_vocabulary(Self::saved()).expect("the saved vocabulary loads")
    }

    fn saved() -> &'static [u8] {
        static SAVED: LazyLock<Vec<u8>> = LazyLock::new(|| SavedPrelude::build(&MacroInterpreter));
        &SAVED
    }
}
