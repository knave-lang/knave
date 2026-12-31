use knave_expand::rust_prelude::RustPrelude;

use super::filled_template::FilledTemplate;
use super::standard_macros::StandardMacros;
use crate::core::{PrimitiveType, RustName};
use crate::emit::runtime::EmittedCode;

pub(super) struct StandardRust;

impl StandardRust {
    const ROOTS: [&'static str; 3] = ["std", "core", "alloc"];
    const CRATE: &'static str = "crate";

    pub fn surely_holds(name: &RustName) -> bool {
        let root = name.first();
        root == FilledTemplate::FILLED_PLACEHOLDER
            || Self::ROOTS.contains(&root)
            || RustPrelude::holds(root)
            || PrimitiveType::named_in_rust(root).is_some()
            || Self::is_the_runtime(name)
    }

    pub fn holds_all_code_of_the_macro(name: &str) -> bool {
        StandardMacros::holding_all_their_code().any(|standard| standard == name)
    }

    fn is_the_runtime(name: &RustName) -> bool {
        name.first() == Self::CRATE && name.second() == Some(EmittedCode::RUNTIME_MODULE)
    }
}
