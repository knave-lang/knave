use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, ModuleId};
use crate::expand::expanded_call::ExpandedCall;
use crate::scope::Scope;

#[derive(Clone, Default)]
pub struct FormWriters {
    modules: FxHashMap<Scope, Rc<[ModuleId]>>,
    templates: FxHashMap<BindingId, Scope>,
}

impl FormWriters {
    pub(super) fn define(&mut self, defined: BindingId, template_writer: Option<Scope>) {
        if let Some(writer) = template_writer.filter(|writer| self.modules.contains_key(writer)) {
            self.templates.insert(defined, writer);
        }
    }

    pub(super) fn record(&mut self, expansion: Scope, call: &ExpandedCall<'_>) {
        let template_writer = self.templates.get(&call.binding).copied();
        let mut modules: Vec<ModuleId> = Self::other_project_module(call).into_iter().collect();
        for writer in [call.written_by, template_writer] {
            for module in self.modules_behind(writer) {
                if !modules.contains(module) {
                    modules.push(*module);
                }
            }
        }
        if !modules.is_empty() {
            self.modules.insert(expansion, modules.into());
        }
    }

    fn other_project_module(call: &ExpandedCall<'_>) -> Option<ModuleId> {
        let other_module =
            (call.defining_module).filter(|_| call.defining_module != call.calling_module);
        other_module.filter(|_| !call.origin.through_prelude)
    }

    pub fn modules_behind(&self, writer: Option<Scope>) -> &[ModuleId] {
        let modules = writer.and_then(|expansion| self.modules.get(&expansion));
        modules.map_or(&[], |modules| modules)
    }
}

#[cfg(test)]
mod tests {
    use super::FormWriters;
    use crate::core::{BindingId, ModuleId};
    use crate::expand::expanded_call::ExpandedCall;
    use crate::expand::origins_fixture::OriginsFixture;
    use crate::scope::{Scope, ScopeKind, Scopes};

    #[derive(Default)]
    struct WritersFixture {
        writers: FormWriters,
        scopes: Scopes,
    }

    impl WritersFixture {
        const CALLED: BindingId = BindingId::from_index(1);
        const GENERATED: BindingId = BindingId::from_index(2);

        fn prelude() -> ModuleId {
            ModuleId::new(0)
        }

        fn caller() -> ModuleId {
            ModuleId::new(3)
        }

        fn own() -> ModuleId {
            ModuleId::new(1)
        }

        fn other() -> ModuleId {
            ModuleId::new(2)
        }

        fn expansion(
            &mut self,
            called: BindingId,
            module: ModuleId,
            written_by: Option<Scope>,
        ) -> Scope {
            let origin = OriginsFixture::origin("program-macro", OriginsFixture::call_site());
            self.record(&ExpandedCall {
                binding: called,
                calling_module: Some(Self::caller()),
                defining_module: Some(module),
                written_by,
                head_writer: None,
                origin: &origin,
            })
        }

        fn prelude_expansion(&mut self, written_by: Option<Scope>) -> Scope {
            let origin =
                OriginsFixture::joined_origin("prelude-macro", OriginsFixture::call_site());
            self.record(&ExpandedCall {
                binding: Self::CALLED,
                calling_module: Some(Self::caller()),
                defining_module: Some(Self::prelude()),
                written_by,
                head_writer: None,
                origin: &origin,
            })
        }

        fn record(&mut self, call: &ExpandedCall<'_>) -> Scope {
            let expansion = self.scopes.fresh(ScopeKind::Introduction);
            self.writers.record(expansion, call);
            expansion
        }

        fn behind(&self, writer: Scope) -> &[ModuleId] {
            self.writers.modules_behind(Some(writer))
        }
    }

    #[test]
    fn a_form_of_the_source_has_no_macro_behind_it() {
        assert!(FormWriters::default().modules_behind(None).is_empty());
    }

    #[test]
    fn a_prelude_macro_that_the_source_calls_has_no_module_behind_it() {
        let mut fixture = WritersFixture::default();
        let prelude = fixture.prelude_expansion(None);
        assert!(fixture.behind(prelude).is_empty());
    }

    #[test]
    fn a_macro_that_its_own_module_calls_has_no_other_module_behind_it() {
        let mut fixture = WritersFixture::default();
        let caller = WritersFixture::caller();
        let own = fixture.expansion(WritersFixture::CALLED, caller, None);
        assert!(fixture.behind(own).is_empty());
    }

    #[test]
    fn a_macro_call_that_a_template_wrote_has_both_modules_behind_it() {
        let mut fixture = WritersFixture::default();
        let outer = fixture.expansion(WritersFixture::CALLED, WritersFixture::own(), None);
        let prelude = fixture.prelude_expansion(Some(outer));
        let inner = fixture.expansion(
            WritersFixture::CALLED,
            WritersFixture::other(),
            Some(prelude),
        );
        assert_eq!(
            fixture.behind(inner),
            [WritersFixture::other(), WritersFixture::own()]
        );
    }

    #[test]
    fn a_generated_macro_has_the_module_that_wrote_its_template_behind_it() {
        let mut fixture = WritersFixture::default();
        let generator = fixture.expansion(WritersFixture::CALLED, WritersFixture::own(), None);
        let writers = &mut fixture.writers;
        writers.define(WritersFixture::GENERATED, Some(generator));
        let generated = fixture.expansion(WritersFixture::GENERATED, WritersFixture::other(), None);
        assert_eq!(
            fixture.behind(generated),
            [WritersFixture::other(), WritersFixture::own()]
        );
    }

    #[test]
    fn a_module_behind_a_form_twice_counts_once() {
        let mut fixture = WritersFixture::default();
        let outer = fixture.expansion(WritersFixture::CALLED, WritersFixture::own(), None);
        let inner = fixture.expansion(WritersFixture::CALLED, WritersFixture::own(), Some(outer));
        assert_eq!(fixture.behind(inner), [WritersFixture::own()]);
    }
}
