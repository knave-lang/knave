use super::fragment::{Code, Precedence};
use crate::types::RustTypeTable;

pub(super) struct BoxCall;

impl BoxCall {
    pub(super) fn of(argument: Code, rust_types: &RustTypeTable) -> Code {
        let boxed = (rust_types.box_binding())
            .and_then(|binding| rust_types.get(binding))
            .expect("an inferred box names the prelude's box type, which is a Rust type");
        Code::joined(
            vec![
                Code::atom(format!("{}::new(", boxed.leading_name())),
                argument,
                Code::atom(")"),
            ],
            Precedence::Atom,
        )
    }
}
