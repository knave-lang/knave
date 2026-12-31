use super::set_aside_facts::SetAsideFacts;
use crate::core::TypeExpr;
use crate::source::Span;
use crate::types::checker::TypeChecker;
use crate::types::component::ComponentCheck;
use crate::types::graph::Definition;

pub(super) struct BodyProbe<'c, 'd> {
    checker: &'c mut TypeChecker,
    members: &'d [&'d Definition<'d>],
}

impl<'c, 'd> BodyProbe<'c, 'd> {
    pub(super) fn new(checker: &'c mut TypeChecker, members: &'d [&'d Definition<'d>]) -> Self {
        Self { checker, members }
    }

    pub(super) fn fails_undeclared(&mut self, candidate: &Definition) -> bool {
        let declaration = self.take_declaration(candidate);
        let fails = self.fails();
        self.restore_declaration(candidate, declaration);
        fails
    }

    fn take_declaration(&mut self, candidate: &Definition) -> Option<(TypeExpr, Span)> {
        let declaration = (self.checker.collected.signatures).remove(&candidate.binding);
        self.record_facts_of(candidate);
        declaration
    }

    fn restore_declaration(
        &mut self,
        candidate: &Definition,
        declaration: Option<(TypeExpr, Span)>,
    ) {
        let restored = declaration.map(|declaration| (candidate.binding, declaration));
        self.checker.collected.signatures.extend(restored);
        self.record_facts_of(candidate);
    }

    fn record_facts_of(&mut self, definition: &Definition) {
        (self.checker.definition_facts()).record(std::slice::from_ref(definition));
    }

    fn fails(&mut self) -> bool {
        let outside = SetAsideFacts::take(self.checker);
        ComponentCheck::new(self.checker, self.members).check();
        let fails = outside.fails_inside(self.checker);
        outside.restore(self.checker, self.members);
        fails
    }
}

#[cfg(test)]
mod tests {
    use super::BodyProbe;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::checker::TypeChecker;
    use crate::types::collected_program_fixture::CollectedProgramFixture;
    use crate::types::component::ComponentCheck;
    use crate::types::graph::{Definition, DefinitionGraph};
    use crate::types::macros::MacroCallSites;
    use crate::types::obligations::{Obligation, ObligationSite};
    use crate::types::rust_definition::RustDefinition;
    use crate::types::ty::{Bound, Type};
    use crate::types::unifier::DeferredEquality;

    struct CandidateFixture {
        collected: CollectedProgramFixture,
    }

    impl CandidateFixture {
        const CHANGED_VECTOR: &str = "(type probed (fn ((mut (vec int))) unit))
(defn probed (years) (push! years 2020))";
        const WRITTEN_ITEM: &str = "(type probed (fn ((mut (vec int))) unit))
(defn probed (years) (set! (at years 0) 2020))";
        const HELD_COPY: &str = "(type probed (fn ((ref int)) int))
(defn probed ((item (ref _))) (len (vec (clone item))))";
        const OPEN_PROJECTION: &str = "(deftrait addable
  (rust \"std::ops::Add\")
  (associated (output left) \"Output\")
  (where () (with i64 i64) (output (option i64)))
  (where () (with f64 f64) (output (option f64))))
(def add-values
  (rust \"{0} + {1}\" (where ((a (addable b)) b) (fn (a b) (output a)))))
(type probed (fn (int) unit))
(defn probed (item) (do (unwrap (add-values item item)) (the unit 1)))";

        fn new(source: &str) -> Self {
            Self {
                collected: CollectedProgramFixture::new(source),
            }
        }

        fn with_candidate(&mut self, act: impl FnOnce(&mut TypeChecker, &Definition)) {
            let (checker, graph) = self.collected.checker_and_graph();
            Self::check_rust_definitions(checker, &graph);
            let candidate = (graph.definitions().iter())
                .find(|definition| {
                    checker.bindings.get(definition.binding).name() == "probed"
                        && checker
                            .collected
                            .signatures
                            .contains_key(&definition.binding)
                })
                .expect("the program declares `probed`");
            act(checker, candidate);
        }

        fn check_rust_definitions(checker: &mut TypeChecker, graph: &DefinitionGraph) {
            let definitions = graph.definitions().iter();
            for definition in definitions.filter(|defined| RustDefinition::of(defined).is_some()) {
                ComponentCheck::new(checker, &[definition]).check();
            }
        }

        fn unrelated_obligation() -> Obligation {
            Obligation {
                bound: Bound::plain(BindingId::from_index(0)),
                implementor: Type::unit(),
                site: ObligationSite {
                    span: MacroCallSites::span(0),
                },
            }
        }

        fn mismatched_equality() -> DeferredEquality {
            DeferredEquality {
                projected: Type::unit(),
                other: Type::Primitive(PrimitiveType::I64),
                span: MacroCallSites::span(0),
            }
        }
    }

    #[test]
    fn a_probed_body_sees_no_written_parameter_and_the_declaration_comes_back() {
        CandidateFixture::new(CandidateFixture::CHANGED_VECTOR).with_candidate(
            |checker, candidate| {
                let members = [candidate];
                let mut probe = BodyProbe::new(checker, &members);
                let declaration = probe.take_declaration(candidate);
                let written = &probe.checker.collected.checking_facts.written_parameters;
                assert!(!written.written_at(candidate.binding, 0));
                probe.restore_declaration(candidate, declaration);
                let collected = &checker.collected;
                let written = &collected.checking_facts.written_parameters;
                assert!(written.written_at(candidate.binding, 0));
                assert!(collected.signatures.contains_key(&candidate.binding));
            },
        );
    }

    #[test]
    fn a_probe_forgets_what_the_body_recorded() {
        for source in [
            CandidateFixture::CHANGED_VECTOR,
            CandidateFixture::WRITTEN_ITEM,
            CandidateFixture::HELD_COPY,
        ] {
            CandidateFixture::new(source).with_candidate(|checker, candidate| {
                let modes = checker.collected.checking_facts.vector_modes.clone();
                let held = checker.collected.body_held_types.clone();
                BodyProbe::new(checker, &[candidate]).fails_undeclared(candidate);
                let collected = &checker.collected;
                assert_eq!(collected.checking_facts.vector_modes, modes);
                assert_eq!(collected.body_held_types, held);
                let assumed = collected.literals.assumed_collection(candidate.binding, 0);
                assert_eq!(assumed, None);
            });
        }
    }

    #[test]
    fn a_probe_leaves_the_obligations_of_other_components_waiting() {
        CandidateFixture::new(CandidateFixture::CHANGED_VECTOR).with_candidate(
            |checker, candidate| {
                let waiting = checker.unifier.postponed().obligations();
                waiting.defer(CandidateFixture::unrelated_obligation());
                BodyProbe::new(checker, &[candidate]).fails_undeclared(candidate);
                assert_eq!(checker.unifier.postponed().obligations().take().len(), 1);
            },
        );
    }
    #[test]
    fn an_equality_of_another_component_fails_no_probe_and_stays_waiting() {
        CandidateFixture::new(CandidateFixture::HELD_COPY).with_candidate(|checker, candidate| {
            let waiting = checker.unifier.postponed().equalities();
            waiting.push(CandidateFixture::mismatched_equality());
            assert!(!BodyProbe::new(checker, &[candidate]).fails_undeclared(candidate));
            assert_eq!(checker.unifier.postponed().equalities().len(), 1);
        });
    }

    #[test]
    fn a_failed_probe_leaves_no_equality_of_its_own_waiting() {
        CandidateFixture::new(CandidateFixture::OPEN_PROJECTION).with_candidate(
            |checker, candidate| {
                assert!(BodyProbe::new(checker, &[candidate]).fails_undeclared(candidate));
                assert!(checker.unifier.postponed().equalities().is_empty());
            },
        );
    }
}
