use crate::types::{TypedBinder, TypedExpr, TypedLambda};

#[derive(Default)]
pub struct EveryBinder<'e> {
    found: Vec<&'e TypedBinder>,
}

impl<'e> EveryBinder<'e> {
    pub fn within(lambda: &'e TypedLambda) -> Vec<&'e TypedBinder> {
        let mut every = Self::default();
        every.found.extend(lambda.binders());
        for expr in lambda.body.expressions() {
            every.collect(expr);
        }
        every.found
    }

    fn collect(&mut self, expr: &'e TypedExpr) {
        self.found.extend(expr.binders());
        for child in expr.children() {
            self.collect(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::closure_marking::sharing_fixture::SharingFixture;

    #[test]
    fn a_matched_destructor_value_keeps_its_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (match (->tag :view (as-str name)) (kept (delay (fn () (len name))))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_destructor_value_in_a_matched_pair_keeps_its_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (let-match ((pair kept number) (pair (->tag :view (as-str name)) 1)) (println number) (delay (fn () (len name)))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_destructor_value_of_a_loop_keeps_its_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (loop (kept (->tag :view (as-str name)) i 0) (if (< i 1) (recur kept (+ i 1)) (delay (fn () (len name))))))"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_matched_value_that_holds_a_borrow_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (match (->glimpse :view (text-of name)) (kept (delay (fn () (len name))))))"
            ),
            [false]
        );
    }
}
