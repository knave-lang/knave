use super::body_walk::BodyWalk;
use super::loan_names::LoanNames;
use super::loan_premises::LoanPremises;
use super::loan_rules::LoanRules;
use crate::source::SourceMap;
use crate::types::{TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanFacts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
}

impl<'p> LoanFacts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::from(LoanPremises::from(program)),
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
    fn heads_each_closure_by_its_position_and_leaves_out_a_function_without_accesses() {
        let source = LoanSource::new(
            "(defn quiet () 1)\n\n(defn main ()\n  (local v (vec 1))\n  (local grow (fn () (push! v 2)))\n  (grow))",
        );
        assert_eq!(
            source.report(),
            "main\n  5:29 change `v`: no live loan\nclosure at 5:15\n  5:29 change `v`: no live loan\n"
        );
    }

    #[test]
    fn a_field_read_through_a_mut_parameter_lends_nothing_in_the_loan_check() {
        let source = LoanSource::new(
            "(defstruct car :make string)\n\n(defn text-of ((text (ref string))) (as-str text))\n\n(defn renamed! ((c (mut car)))\n  (local make (text-of (:make c)))\n  (set! (:make c) (str \"b\"))\n  (println make))\n\n(defn main () (println 1))",
        );
        let change = source.line_of("change `c.make`");
        assert!(change.ends_with("no live loan"), "{change}");
    }
}
