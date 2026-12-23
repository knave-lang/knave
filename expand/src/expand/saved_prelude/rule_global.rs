use std::rc::Rc;

use crate::core::{Builtin, Expr};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum RuleGlobal {
    Builtin(Builtin),
    Definition(Rc<Expr>),
}
