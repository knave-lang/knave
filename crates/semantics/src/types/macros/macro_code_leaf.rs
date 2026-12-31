use crate::core::Builtin;
use crate::reader::Form;

#[derive(Clone, Debug)]
pub enum MacroCodeLeaf {
    Quote(Form),
    Builtin(Builtin),
}
