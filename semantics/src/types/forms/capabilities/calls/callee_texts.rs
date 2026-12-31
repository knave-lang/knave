use crate::types::signatures::WrittenExtent;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait CalleeTexts {
    fn written_parameter(&self, callee: &TypedExpr, position: usize) -> WrittenExtent;
    fn annotates_function(&self, callee: &TypedExpr, position: usize) -> bool;
}
