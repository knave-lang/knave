use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::binder_site::BinderSite;
use super::expanded_call::ExpandedCall;
use super::macro_home::MacroHome;
use crate::core::BindingId;
use crate::scope::Scope;
use crate::source::{SourceMap, Span};

#[derive(Default)]
pub struct IntroducingMacros {
    expansions: FxHashMap<Scope, Expansion>,
    generator_calls: FxHashMap<BindingId, Span>,
}

pub struct ProjectWriter {
    name: Rc<str>,
    generator_call: Option<Span>,
}

impl ProjectWriter {
    pub fn name(&self) -> Rc<str> {
        Rc::clone(&self.name)
    }

    pub fn passed_in(&self, site: &BinderSite<'_>, sources: &SourceMap, written: Span) -> bool {
        self.generator_call
            .is_some_and(|generator_call| generator_call.contains(written))
            && site.is_spelled_at(sources, written)
    }
}

enum Expansion {
    Prelude {
        call_writer: Option<Scope>,
    },
    Program {
        name: Rc<str>,
        call_site: Span,
        generator_call: Option<Span>,
    },
    Elsewhere {
        call_site: Span,
    },
}

impl IntroducingMacros {
    pub fn record_generated_macro(&mut self, binding: BindingId, definition_writer: Option<Scope>) {
        if let Some(generator_call) = self.generator_call_of(definition_writer) {
            self.generator_calls.insert(binding, generator_call);
        }
    }

    pub fn record(&mut self, introduction: Scope, call: ExpandedCall) {
        let expansion = match call.home {
            MacroHome::Prelude => Expansion::Prelude {
                call_writer: call.head_writer.filter(|writer| *writer < introduction),
            },
            MacroHome::Program(name) => Expansion::Program {
                name,
                call_site: call.call_site,
                generator_call: self.generator_calls.get(&call.binding).copied(),
            },
            MacroHome::Elsewhere => Expansion::Elsewhere {
                call_site: call.call_site,
            },
        };
        self.expansions.insert(introduction, expansion);
    }

    pub fn project_writer_among(
        &self,
        mut introductions_oldest_first: impl Iterator<Item = Scope>,
    ) -> Option<ProjectWriter> {
        let writer = introductions_oldest_first
            .find_map(|introduction| self.expansions.get(&introduction))?;
        match writer {
            Expansion::Program {
                name,
                generator_call,
                ..
            } => Some(ProjectWriter {
                name: Rc::clone(name),
                generator_call: *generator_call,
            }),
            Expansion::Prelude { .. } | Expansion::Elsewhere { .. } => None,
        }
    }

    fn generator_call_of(&self, definition_writer: Option<Scope>) -> Option<Span> {
        let mut writer = definition_writer;
        while let Some(expansion) = writer.and_then(|scope| self.expansions.get(&scope)) {
            match expansion {
                Expansion::Prelude { call_writer } => writer = *call_writer,
                Expansion::Program { call_site, .. } | Expansion::Elsewhere { call_site } => {
                    return Some(*call_site);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::IntroducingMacros;
    use crate::core::BindingId;
    use crate::expand::expanded_call::ExpandedCall;
    use crate::expand::macro_home::MacroHome;
    use crate::expand::origins_fixture::OriginsFixture;
    use crate::scope::{Scope, ScopeKind, Scopes};
    use crate::source::Span;

    struct WalkFixture {
        macros: IntroducingMacros,
        scopes: Scopes,
    }

    impl WalkFixture {
        const DEADLINE: Duration = Duration::from_secs(5);
        const CALLED: BindingId = BindingId::from_index(1);
        const DEFINED: BindingId = BindingId::from_index(2);

        fn ends_within_deadline(build: fn(&mut Self) -> Option<Scope>) -> bool {
            let (finished, ended) = mpsc::channel();
            thread::spawn(move || {
                let mut fixture = Self {
                    macros: IntroducingMacros::default(),
                    scopes: Scopes::default(),
                };
                let definition_writer = build(&mut fixture);
                fixture
                    .macros
                    .record_generated_macro(Self::DEFINED, definition_writer);
                finished.send(()).ok();
            });
            ended.recv_timeout(Self::DEADLINE).is_ok()
        }

        fn default_walk() -> Self {
            Self {
                macros: IntroducingMacros::default(),
                scopes: Scopes::default(),
            }
        }

        fn fresh(&mut self) -> Scope {
            self.scopes.fresh(ScopeKind::Introduction)
        }

        fn record_prelude_call(&mut self, introduction: Scope, head_writer: Scope) {
            self.record_call(introduction, Some(head_writer), MacroHome::Prelude);
        }

        fn record_call(
            &mut self,
            introduction: Scope,
            head_writer: Option<Scope>,
            home: MacroHome,
        ) {
            let call = ExpandedCall {
                binding: Self::CALLED,
                call_site: OriginsFixture::call_site(),
                head_writer,
                home,
            };
            self.macros.record(introduction, call);
        }

        fn writer_name(&self, carried: &[Scope]) -> Option<String> {
            let writer = self.macros.project_writer_among(carried.iter().copied());
            writer.map(|writer| writer.name().to_string())
        }

        fn program(name: &str) -> MacroHome {
            MacroHome::Program(Rc::from(name))
        }
    }

    struct GeneratorFixture {
        walk: WalkFixture,
    }

    impl GeneratorFixture {
        const GENERATED: BindingId = BindingId::from_index(3);

        fn new() -> Self {
            Self {
                walk: WalkFixture::default_walk(),
            }
        }

        fn generator_call_through(&mut self, generator: MacroHome) -> Option<Span> {
            let generator_expansion = self.walk.fresh();
            self.walk.record_call(generator_expansion, None, generator);
            let definition_macro = self.walk.fresh();
            self.walk
                .record_prelude_call(definition_macro, generator_expansion);
            self.walk
                .macros
                .record_generated_macro(Self::GENERATED, Some(definition_macro));
            let generated_expansion = self.walk.fresh();
            let call = ExpandedCall {
                binding: Self::GENERATED,
                call_site: OriginsFixture::span(2, 0, 1),
                head_writer: None,
                home: WalkFixture::program("generated"),
            };
            self.walk.macros.record(generated_expansion, call);
            let writer = self
                .walk
                .macros
                .project_writer_among([generated_expansion].into_iter())?;
            writer.generator_call
        }
    }

    #[test]
    fn the_oldest_carried_expansion_writes_the_binder() {
        let mut fixture = WalkFixture::default_walk();
        let older = fixture.fresh();
        let newer = fixture.fresh();
        fixture.record_call(older, None, WalkFixture::program("outer"));
        fixture.record_call(newer, None, WalkFixture::program("inner"));
        assert_eq!(
            fixture.writer_name(&[older, newer]),
            Some("outer".to_string())
        );
    }

    #[test]
    fn an_unrecorded_scope_is_passed_over() {
        let mut fixture = WalkFixture::default_walk();
        let unrecorded = fixture.fresh();
        let recorded = fixture.fresh();
        fixture.record_call(recorded, None, WalkFixture::program("own"));
        assert_eq!(
            fixture.writer_name(&[unrecorded, recorded]),
            Some("own".to_string())
        );
    }

    #[test]
    fn a_binder_an_outside_macro_writes_has_no_project_writer() {
        let mut fixture = WalkFixture::default_walk();
        let outside = fixture.fresh();
        let program = fixture.fresh();
        fixture.record_call(outside, None, MacroHome::Elsewhere);
        fixture.record_call(program, None, WalkFixture::program("own"));
        assert_eq!(fixture.writer_name(&[outside, program]), None);
    }

    #[test]
    fn a_binder_the_prelude_writes_has_no_project_writer() {
        let mut fixture = WalkFixture::default_walk();
        let prelude = fixture.fresh();
        let program = fixture.fresh();
        fixture.record_call(prelude, None, MacroHome::Prelude);
        fixture.record_call(program, None, WalkFixture::program("own"));
        assert_eq!(fixture.writer_name(&[prelude, program]), None);
    }

    #[test]
    fn a_program_generator_through_a_prelude_definition_gives_its_call() {
        let found = GeneratorFixture::new().generator_call_through(WalkFixture::program("gen"));
        assert_eq!(found, Some(OriginsFixture::call_site()));
    }

    #[test]
    fn an_outside_generator_through_a_prelude_definition_gives_its_call() {
        let found = GeneratorFixture::new().generator_call_through(MacroHome::Elsewhere);
        assert_eq!(found, Some(OriginsFixture::call_site()));
    }

    #[test]
    fn a_macro_the_prelude_alone_defines_is_not_generated() {
        let found = GeneratorFixture::new().generator_call_through(MacroHome::Prelude);
        assert_eq!(found, None);
    }

    #[test]
    fn a_call_written_by_its_own_expansion_ends_the_walk() {
        assert!(WalkFixture::ends_within_deadline(|fixture| {
            let expansion = fixture.fresh();
            fixture.record_prelude_call(expansion, expansion);
            Some(expansion)
        }));
    }

    #[test]
    fn a_call_written_by_a_newer_expansion_ends_the_walk() {
        assert!(WalkFixture::ends_within_deadline(|fixture| {
            let older = fixture.fresh();
            let newer = fixture.fresh();
            fixture.record_prelude_call(older, newer);
            fixture.record_prelude_call(newer, older);
            Some(newer)
        }));
    }
}
