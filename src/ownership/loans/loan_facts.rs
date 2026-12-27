use super::body_walk::BodyWalk;
use super::loan_names::LoanNames;
use super::walk_rules::WalkRules;
use crate::source::SourceMap;
use crate::types::{TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanFacts<'p> {
    program: &'p TypedProgram,
    rules: WalkRules<'p>,
}

impl<'p> LoanFacts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: WalkRules::of_places(program),
        }
    }

    pub fn report(&self, sources: &SourceMap) -> String {
        let names = LoanNames::new(&self.program.bindings, sources);
        self.functions()
            .map(|(name, lambda)| self.body_report(name.to_string(), lambda, &names))
            .collect()
    }

    pub fn functions(&self) -> impl Iterator<Item = (&'p str, &'p TypedLambda)> + '_ {
        self.program
            .entry_module()
            .definitions
            .iter()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((
                    self.program.bindings.get(definition.binding).name(),
                    lambda.as_ref(),
                )),
                _ => None,
            })
    }

    fn body_report(
        &self,
        heading: String,
        lambda: &'p TypedLambda,
        names: &LoanNames<'_>,
    ) -> String {
        let facts = BodyWalk::new(&self.rules).walk(lambda);
        let accesses: String = facts
            .accesses_with_every_live_loan()
            .iter()
            .map(|access| format!("  {}\n", access.written(names)))
            .collect();
        let closures: String = facts
            .closures()
            .iter()
            .map(|closure| self.body_report(closure.heading(names), closure.lambda(), names))
            .collect();
        let own = if accesses.is_empty() {
            String::new()
        } else {
            format!("{heading}\n{accesses}")
        };
        own + &closures
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    #[test]
    fn reports_a_loan_held_by_a_local_across_a_change() {
        let source = LoanSource::new(
            "(defn main ()\n  (local v (vec 1 2))\n  (local r (at v 0))\n  (push! v 4)\n  (println r))",
        );
        assert_eq!(
            source.line_of("change `v`"),
            "4:10 change `v`: `v` lent at 3:16, held by `r`"
        );
    }

    #[test]
    fn reports_the_loan_of_the_check_that_mapped_items_keep() {
        let source = LoanSource::new(
            "(defn main ()\n  (let (v (vec \"a\")\n        r (the (vec (ref str)) (collect (map v (fn (x) (deref x))))))\n    (push! v \"c\")\n    (println (len r) (len v))))",
        );
        assert_eq!(source.conflict_positions(), ["4:12"]);
        assert_eq!(
            source.line_of("change `v`"),
            "4:12 change `v`: `v` lent at 3:46, held by `r`"
        );
    }

    #[test]
    fn reports_the_loan_of_the_check_that_a_closure_takes() {
        let source = LoanSource::new(
            "(defn main ()\n  (local v (vec 1 2))\n  (local keep (fn (x) x))\n  (local r (keep (at v 0)))\n  (push! v 4)\n  (println r))",
        );
        assert_eq!(source.conflict_positions(), ["5:10"]);
        assert_eq!(
            source.line_of("change `v`"),
            "5:10 change `v`: `v` lent at 4:22, held by `r`"
        );
    }

    #[test]
    fn heads_each_closure_by_its_position_and_leaves_out_a_function_without_accesses() {
        let source = LoanSource::new(
            "(defn quiet () 1)\n\n(defn main ()\n  (local v (vec 1))\n  (local grow (fn () (push! v 2)))\n  (grow))",
        );
        assert_eq!(
            source.report(),
            "main\n  5:29 change `v`: no live loan\nclosure at 5:15\n  5:29 change `v`: no live loan\n"
        );
    }
}
