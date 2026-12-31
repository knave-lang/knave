use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::binder_site::BinderSite;
use super::expanded_call::ExpandedCall;
use super::macro_origins::ReceivedForms;
use crate::core::{BindingId, TextOrigin};
use crate::reader::Symbol;
use crate::scope::Scope;
use crate::source::{SourceMap, Span};

#[derive(Default)]
pub struct IntroducingMacros {
    expansions: FxHashMap<Scope, Expansion>,
    generators: FxHashMap<BindingId, Scope>,
}

pub struct ProjectWriter {
    name: Rc<str>,
    generator_call: Option<Span>,
}

impl ProjectWriter {
    pub fn name(&self) -> Rc<str> {
        Rc::clone(&self.name)
    }

    pub(super) fn passed_in(
        &self,
        site: &BinderSite<'_>,
        sources: &SourceMap,
        written: Span,
    ) -> bool {
        self.generator_call
            .is_some_and(|generator_call| generator_call.contains(written))
            && site.is_spelled_at(sources, written)
    }
}

struct Expansion {
    name: Rc<str>,
    call_site: Span,
    through_prelude: bool,
    in_project: bool,
    call_writer: Option<Scope>,
    form_writer: Option<Scope>,
    generator: Option<Scope>,
}

impl IntroducingMacros {
    pub fn define(&mut self, binding: BindingId, definition_writer: Option<Scope>) {
        let mut writer = definition_writer;
        while let Some(expansion) = writer.and_then(|scope| self.expansions.get(&scope))
            && expansion.through_prelude
        {
            writer = expansion.call_writer;
        }
        if let Some(generator) = writer {
            self.generators.insert(binding, generator);
        }
    }

    pub fn record(&mut self, introduction: Scope, call: &ExpandedCall<'_>) {
        let expansion = Expansion {
            name: Rc::clone(&call.origin.name),
            call_site: call.origin.call_site,
            through_prelude: call.origin.through_prelude,
            in_project: call.origin.in_project,
            call_writer: call.head_writer.filter(|writer| *writer < introduction),
            form_writer: call.written_by,
            generator: self.generators.get(&call.binding).copied(),
        };
        self.expansions.insert(introduction, expansion);
    }

    pub fn text_origin(&self, mut introductions: impl Iterator<Item = Scope>) -> TextOrigin {
        let all_in_the_prelude = introductions.all(|introduction| {
            let expansion = self.expansions.get(&introduction);
            expansion.is_some_and(|expansion| expansion.through_prelude)
        });
        if all_in_the_prelude {
            TextOrigin::Embedded
        } else {
            TextOrigin::Written
        }
    }

    pub fn project_writer_of(&self, binder: &Symbol) -> Option<ProjectWriter> {
        let writer = self.writer_of(binder)?;
        writer.in_project.then(|| ProjectWriter {
            name: Rc::clone(&writer.name),
            generator_call: writer
                .generator
                .and_then(|generator| self.expansions.get(&generator))
                .map(|generator| generator.call_site),
        })
    }

    pub fn forms_received_by_the_program(&self) -> ReceivedForms {
        let mut calls = FxHashMap::default();
        for (introduction, expansion) in &self.expansions {
            if !expansion.through_prelude {
                self.follow_writers(*introduction, &mut calls);
            }
        }
        ReceivedForms::of_calls(calls.into_values())
    }

    fn follow_writers(&self, introduction: Scope, calls: &mut FxHashMap<Scope, Span>) {
        let mut writer = Some(introduction);
        while let Some(scope) = writer
            && let Some(expansion) = self.expansions.get(&scope)
            && calls.insert(scope, expansion.call_site).is_none()
        {
            writer = expansion.form_writer;
        }
    }

    fn writer_of(&self, binder: &Symbol) -> Option<&Expansion> {
        self.expansions
            .iter()
            .filter(|(introduction, _)| binder.scopes().contains(**introduction))
            .min_by_key(|(introduction, _)| **introduction)
            .map(|(_, expansion)| expansion)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::IntroducingMacros;
    use crate::core::{BindingId, TextOrigin};
    use crate::expand::expanded_call::ExpandedCall;
    use crate::expand::macro_origin::MacroOrigin;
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

        fn new() -> Self {
            Self {
                macros: IntroducingMacros::default(),
                scopes: Scopes::default(),
            }
        }

        fn ends_within_deadline(build: fn(&mut Self) -> Option<Scope>) -> bool {
            let (finished, ended) = mpsc::channel();
            thread::spawn(move || {
                let mut fixture = Self::new();
                let definition_writer = build(&mut fixture);
                fixture.macros.define(Self::DEFINED, definition_writer);
                finished.send(()).ok();
            });
            ended.recv_timeout(Self::DEADLINE).is_ok()
        }

        fn program_call() -> Span {
            OriginsFixture::span(1, 30, 40)
        }

        fn fresh(&mut self) -> Scope {
            self.scopes.fresh(ScopeKind::Introduction)
        }

        fn record_program_call(&mut self, introduction: Scope) {
            self.record_program_call_written_by(introduction, None);
        }

        fn record_program_call_written_by(&mut self, introduction: Scope, writer: Option<Scope>) {
            let origin = OriginsFixture::origin("program-macro", Self::program_call());
            self.record(introduction, (None, writer), &origin);
        }

        fn record_prelude_call(&mut self, introduction: Scope, head_writer: Scope) {
            let origin =
                OriginsFixture::joined_origin("prelude-macro", OriginsFixture::call_site());
            self.record(introduction, (Some(head_writer), None), &origin);
        }

        fn record(
            &mut self,
            introduction: Scope,
            (head_writer, written_by): (Option<Scope>, Option<Scope>),
            origin: &MacroOrigin,
        ) {
            let call = ExpandedCall {
                binding: Self::CALLED,
                calling_module: None,
                defining_module: None,
                written_by,
                head_writer,
                origin,
            };
            self.macros.record(introduction, &call);
        }
    }

    #[test]
    fn a_program_macro_receives_the_forms_of_its_call_and_no_other() {
        let mut fixture = WalkFixture::new();
        let program = fixture.fresh();
        fixture.record_program_call(program);
        let received = |form| fixture.macros.forms_received_by_the_program().contain(form);
        assert!(received(WalkFixture::program_call()));
        assert!(!received(OriginsFixture::call_site()));
    }

    #[test]
    fn a_prelude_macro_passes_its_forms_to_the_program_macro_call_it_writes() {
        let mut fixture = WalkFixture::new();
        let (prelude, program) = (fixture.fresh(), fixture.fresh());
        fixture.record_prelude_call(prelude, prelude);
        let received = |fixture: &WalkFixture| {
            (fixture.macros.forms_received_by_the_program()).contain(OriginsFixture::call_site())
        };
        assert!(!received(&fixture));
        fixture.record_program_call_written_by(program, Some(prelude));
        assert!(received(&fixture));
    }

    #[test]
    fn a_text_is_embedded_only_if_the_prelude_made_each_of_its_introductions() {
        let mut fixture = WalkFixture::new();
        let (prelude, program, unrecorded) = (fixture.fresh(), fixture.fresh(), fixture.fresh());
        fixture.record_prelude_call(prelude, prelude);
        fixture.record_program_call(program);
        let origin = |scopes: &[Scope]| fixture.macros.text_origin(scopes.iter().copied());
        assert_eq!(origin(&[prelude]), TextOrigin::Embedded);
        assert_eq!(origin(&[prelude, program]), TextOrigin::Written);
        assert_eq!(origin(&[unrecorded]), TextOrigin::Written);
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
