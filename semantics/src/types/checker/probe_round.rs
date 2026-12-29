mod body_probe;
mod body_probes;
pub(in crate::types) mod pattern_round;
mod set_aside_facts;

use rustc_hash::FxHashSet;

use super::TypeChecker;
use crate::core::BindingId;
use crate::expand::Program;
use crate::types::component::DefinitionChecks;
use crate::types::graph::DefinitionGraph;
use crate::types::runs::RoundFacts;
use body_probes::BodyProbes;

pub(in crate::types) struct ProbeRound<'r> {
    program: &'r Program,
    graph: &'r DefinitionGraph<'r>,
    facts: &'r RoundFacts,
}

impl<'r> ProbeRound<'r> {
    pub(in crate::types) fn new(
        program: &'r Program,
        graph: &'r DefinitionGraph<'r>,
        facts: &'r RoundFacts,
    ) -> Self {
        Self {
            program,
            graph,
            facts,
        }
    }

    pub(in crate::types) fn failing_alone(
        &self,
        mut checker: TypeChecker,
        candidates: &FxHashSet<BindingId>,
    ) -> Vec<BindingId> {
        let mut absorption = checker.collect_program(self.program, self.graph, self.facts);
        let copying = self.facts.copies().copying();
        let mut probes = BodyProbes::new(candidates, self.graph.dependencies(), copying);
        DefinitionChecks::new(&mut checker, self.graph, &mut probes)
            .check(self.program.entry.function, &mut absorption);
        probes.into_failing()
    }
}

#[cfg(test)]
mod tests {
    use crate::typed_fixtures::TypedSource;
    use crate::types::{CheckRun, DefinitionGraph, RunRules};

    struct ProbeFixture {
        source: TypedSource,
    }

    impl ProbeFixture {
        const FAILURE: &str =
            "(defenum failure (number (parse-error int)) (flag (parse-error bool)))
(type number (fn ((ref str)) (result int (parse-error int))))
(defn number (text) (parse text))
(type flag (fn ((ref str)) (result bool (parse-error bool))))
(defn flag (text) (parse text))
";

        fn new(definitions: &str) -> Self {
            Self {
                source: TypedSource::expand(&format!("{}{definitions}", Self::FAILURE)),
            }
        }

        fn failing_alone(&self, candidates: &[&str]) -> Vec<String> {
            let program = self.source.program();
            let candidates = (candidates.iter())
                .map(|name| self.source.binding_named(name))
                .collect();
            CheckRun::new(program, &DefinitionGraph::of(program), RunRules::default())
                .failing_alone(&candidates)
                .into_iter()
                .map(|failing| program.bindings.get(failing).name().to_string())
                .collect()
        }
    }

    #[test]
    fn a_body_that_tries_two_errors_fails_without_its_declaration() {
        let fixture = ProbeFixture::new(
            "(type both (fn ((ref str)) (result bool failure)))
(defn both (text) (do (try (number text)) (ok (try (flag text)))))
(defn main () (println (unwrap-ok (both \"1\"))))",
        );
        assert_eq!(fixture.failing_alone(&["both", "number"]), ["both"]);
    }

    #[test]
    fn a_recursion_with_one_candidate_is_probed_and_one_with_two_stays_open() {
        let fixture = ProbeFixture::new(
            "(type ping (fn ((ref str) int) (result bool failure)))
(defn ping (text n) (do (try (number text)) (try (flag text)) (pong text n)))
(type pong (fn ((ref str) int) (result bool failure)))
(defn pong (text n) (if (= n 0) (ok true) (ping text (- n 1))))
(defn main () (println (unwrap-ok (ping \"1\" 1))))",
        );
        assert_eq!(fixture.failing_alone(&["ping"]), ["ping"]);
        assert!(fixture.failing_alone(&["pong"]).is_empty());
        assert!(fixture.failing_alone(&["ping", "pong"]).is_empty());
    }

    #[test]
    fn a_body_with_an_unsettled_collection_stays_open() {
        let fixture = ProbeFixture::new(
            "(type both (fn ((ref str) (mut (vec int))) (result bool failure)))
(defn both (text items)
  (do (set! (at items 0) 2) (try (number text)) (ok (try (flag text)))))
(defn main ()
  (local items (vec 1))
  (println (unwrap-ok (both \"1\" items))))",
        );
        assert!(fixture.failing_alone(&["both"]).is_empty());
    }

    #[test]
    fn a_body_that_reads_a_field_of_an_open_value_stays_open() {
        let fixture = ProbeFixture::new(
            "(defstruct car :year int)
(defstruct bus :year int)
(type both (fn ((ref str) (ref car)) (result int failure)))
(defn both (text car) (do (println (:year car)) (try (number text)) (try (flag text)) (ok 1)))
(defn main () (println (unwrap-ok (both \"1\" (->car :year 1)))))",
        );
        assert!(fixture.failing_alone(&["both"]).is_empty());
    }

    #[test]
    fn a_body_that_reads_a_value_of_an_open_type_stays_open() {
        let fixture = ProbeFixture::new(
            "(def nothing none)
(type both (fn ((ref str)) (result bool failure)))
(defn both (text)
  (do (try (number text)) (match nothing ((some x) (println (+ x 1))) (none (do))) (ok (try (flag text)))))
(defn main () (println (unwrap-ok (both \"1\"))))",
        );
        assert!(fixture.failing_alone(&["both"]).is_empty());
    }

    #[test]
    fn a_caller_of_a_failing_body_is_probed_too() {
        let fixture = ProbeFixture::new(
            "(type inner (fn ((ref str)) (result bool failure)))
(defn inner (text) (do (try (number text)) (ok (try (flag text)))))
(type outer (fn ((ref str)) (result bool failure)))
(defn outer (text) (do (inner text) (try (number text)) (ok (try (flag text)))))
(defn main () (println (unwrap-ok (outer \"1\"))))",
        );
        assert_eq!(
            fixture.failing_alone(&["inner", "outer"]),
            ["inner", "outer"]
        );
    }

    #[test]
    fn a_program_that_fails_its_check_gets_no_probe() {
        let fixture = ProbeFixture::new(
            "(type both (fn ((ref str)) (result bool failure)))
(defn both (text) (do (try (number text)) (ok (try (flag text)))))
(defn main () (println (+ 1 true)))",
        );
        assert!(fixture.failing_alone(&["both"]).is_empty());
    }

    #[test]
    fn a_caller_of_a_copied_reader_gets_no_probe() {
        let fixture = ProbeFixture::new(
            "(defstruct cat :age int)
(defstruct drone :age bool)
(defn age-of (x) (:age x))
(type both (fn ((ref str)) (result bool failure)))
(defn both (text)
  (do (try (number text)) (age-of (->cat 1)) (ok (try (flag text)))))
(defn main ()
  (println (age-of (->drone true)))
  (println (unwrap-ok (both \"1\"))))",
        );
        assert!(fixture.failing_alone(&["both"]).is_empty());
    }
}
