use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::lambda_address::LambdaAddress;
use crate::types::{ClosureFacts, TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub struct LambdaMarks<T> {
    marks: FxHashMap<LambdaAddress, T>,
}

impl<T> Default for LambdaMarks<T> {
    fn default() -> Self {
        Self {
            marks: FxHashMap::default(),
        }
    }
}

impl<T> LambdaMarks<T> {
    pub fn insert(&mut self, lambda: &TypedLambda, mark: T) {
        self.marks.insert(LambdaAddress::of(lambda), mark);
    }

    pub fn write(&self, program: &mut TypedProgram, write: impl Fn(&mut ClosureFacts, &T)) {
        if self.marks.is_empty() {
            return;
        }
        for definition in program
            .modules
            .iter_mut()
            .flat_map(|module| &mut module.definitions)
        {
            self.write_expr(&mut definition.value, &write);
        }
    }

    fn write_expr(&self, expr: &mut TypedExpr, write: &impl Fn(&mut ClosureFacts, &T)) {
        if let TypedExprKind::Fn(lambda) = &mut expr.kind {
            self.write_lambda(lambda, write);
        }
        for child in expr.children_mut() {
            self.write_expr(child, write);
        }
    }

    fn write_lambda(&self, lambda: &mut Rc<TypedLambda>, write: &impl Fn(&mut ClosureFacts, &T)) {
        if let Some(mark) = self.marks.get(&LambdaAddress::of(lambda)) {
            write(&mut Rc::make_mut(lambda).facts, mark);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LambdaMarks;
    use crate::ownership::lambda_source::LambdaSource;

    struct MarksFixture {
        source: LambdaSource,
    }

    impl MarksFixture {
        const CLOSURE: &str = "
            (defn main ()
              (local base 1)
              (local add (fn (y) (+ y base)))
              (println (add 2)))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::CLOSURE),
            }
        }

        fn marked(&self, name: &str) -> LambdaMarks<()> {
            let mut marks = LambdaMarks::default();
            marks.insert(self.source.lambda(name), ());
            marks
        }

        fn writes_a_move(mut self, marks: &LambdaMarks<()>, name: &str) -> bool {
            marks.write(self.source.program_mut(), |facts, ()| facts.is_move = true);
            self.source.lambda(name).facts.is_move
        }
    }

    #[test]
    fn an_empty_mark_set_writes_no_lambda() {
        let marks = LambdaMarks::default();
        assert!(!MarksFixture::new().writes_a_move(&marks, "add"));
    }

    #[test]
    fn a_marked_lambda_gets_its_mark_written() {
        let fixture = MarksFixture::new();
        let marks = fixture.marked("add");
        assert!(fixture.writes_a_move(&marks, "add"));
    }
}
