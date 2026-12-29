use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::lambda_address::LambdaAddress;
use super::lambda_nesting::LambdaNesting;
use crate::types::{ClosureFacts, TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub struct MarkedLambdaWalk {
    marked: FxHashSet<LambdaAddress>,
    ancestors: FxHashSet<LambdaAddress>,
}

impl MarkedLambdaWalk {
    pub fn new(marked: FxHashSet<LambdaAddress>, nesting: &LambdaNesting<'_>) -> Self {
        Self {
            ancestors: nesting.ancestors_of(&marked),
            marked,
        }
    }

    pub fn write(
        &self,
        program: &mut TypedProgram,
        write: impl Fn(LambdaAddress, &mut ClosureFacts),
    ) {
        if self.marked.is_empty() {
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

    fn write_expr(&self, expr: &mut TypedExpr, write: &impl Fn(LambdaAddress, &mut ClosureFacts)) {
        if let TypedExprKind::Fn(lambda) = &mut expr.kind {
            self.write_lambda(lambda, write);
            return;
        }
        for child in expr.children_mut() {
            self.write_expr(child, write);
        }
    }

    fn write_lambda(
        &self,
        lambda: &mut Rc<TypedLambda>,
        write: &impl Fn(LambdaAddress, &mut ClosureFacts),
    ) {
        let address = LambdaAddress::of(lambda);
        if self.marked.contains(&address) {
            write(address, &mut Rc::make_mut(lambda).facts);
        }
        if self.ancestors.contains(&address) {
            for child in Rc::make_mut(lambda).body.expressions_mut() {
                self.write_expr(child, write);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MarkedLambdaWalk;
    use crate::ownership::lambda_address::LambdaAddress;
    use crate::ownership::lambda_nesting::LambdaNesting;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::CaptureMode;
    use rustc_hash::FxHashSet;

    struct WalkFixture {
        source: LambdaSource,
    }

    impl WalkFixture {
        const CLOSURES: &str = "
            (defn main ()
              (local base 1)
              (local add (fn (y) (+ y base)))
              (local make (fn () (local inner (fn () base)) inner))
              (println (add 2) ((make))))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::CLOSURES),
            }
        }

        fn marked(&self, names: &[&str]) -> FxHashSet<LambdaAddress> {
            names
                .iter()
                .map(|name| LambdaAddress::of(self.source.lambda(name)))
                .collect()
        }

        fn writes_a_move(mut self, marked: FxHashSet<LambdaAddress>, name: &str) -> bool {
            let nesting = LambdaNesting::of(self.source.program());
            let walk = MarkedLambdaWalk::new(marked, &nesting);
            walk.write(self.source.program_mut(), |_, facts| {
                facts.capture_mode = CaptureMode::ByMove
            });
            self.source.lambda(name).facts.is_move()
        }
    }

    #[test]
    fn an_empty_mark_set_writes_no_lambda() {
        assert!(!WalkFixture::new().writes_a_move(FxHashSet::default(), "add"));
    }

    #[test]
    fn a_marked_lambda_gets_its_mark_written() {
        let fixture = WalkFixture::new();
        let marked = fixture.marked(&["add"]);
        assert!(fixture.writes_a_move(marked, "add"));
    }

    #[test]
    fn a_marked_lambda_inside_another_lambda_gets_its_mark_written() {
        let fixture = WalkFixture::new();
        let marked = fixture.marked(&["inner"]);
        assert!(fixture.writes_a_move(marked, "inner"));
    }

    #[test]
    fn an_unmarked_lambda_keeps_its_facts() {
        let fixture = WalkFixture::new();
        let marked = fixture.marked(&["inner"]);
        assert!(!fixture.writes_a_move(marked, "add"));
    }
}
