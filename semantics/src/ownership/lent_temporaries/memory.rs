use super::drop_point::DropPoint;
use super::question::Question;
use crate::types::TypedExpr;

pub(super) trait Memory: Sized {
    fn of_another_walk(&self) -> Self;

    fn of_the_walk_at(&self, point: &DropPoint) -> Self;

    fn answer_once<T>(&self, question: Question, follow: impl FnOnce() -> Option<T>) -> Option<T>;

    fn search_once<T>(&self, call: &TypedExpr, search: impl FnOnce() -> Option<T>) -> Option<T>;
}
