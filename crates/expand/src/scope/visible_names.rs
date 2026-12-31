use std::ops::RangeInclusive;
use std::rc::Rc;

use super::ScopeSet;
use super::largest_candidates::LargestCandidates;
use super::name_entries::NameEntries;
use super::name_entry::NameEntry;
use super::name_key::NameKey;
use super::phase::Phase;
use super::qualified_entries::QualifiedEntries;
use super::table_names::TableNames;
use crate::core::{BindingId, Namespace};
use crate::diagnostic::SimilarName;
use crate::reader::Symbol;

#[derive(Clone, Copy)]
pub struct VisibleNames<'t> {
    table: TableNames<'t>,
}

impl<'t> VisibleNames<'t> {
    #[inline(always)]
    pub(super) fn new(table: TableNames<'t>) -> Self {
        Self { table }
    }

    pub fn nearby<'s>(
        self,
        symbol: &'s Symbol,
        namespace: Namespace,
        phase: Phase,
    ) -> NearbyNames<'t, 's> {
        NearbyNames {
            names: self,
            symbol,
            namespace,
            phase,
        }
    }

    pub fn bindings(
        &self,
        scopes: &ScopeSet,
        namespace: Namespace,
        phase: Phase,
    ) -> Vec<BindingId> {
        let own = self
            .table
            .entries
            .iter()
            .filter(|((_, entry_namespace), _)| *entry_namespace == namespace)
            .map(|(_, entries)| entries);
        own.chain(self.table.prelude.all_of(namespace))
            .flat_map(|entries| entries.visible(scopes, phase))
            .map(|entry| entry.binding())
            .collect()
    }

    pub fn qualified_entries_ending_in(
        &self,
        last_segment: &Symbol,
        namespace: Namespace,
        phase: Phase,
    ) -> QualifiedEntries<'t> {
        QualifiedEntries::new(
            self.qualified_entries(last_segment, namespace, phase),
            self.table.uses,
        )
    }

    #[inline(always)]
    pub fn largest_candidates(
        &self,
        symbol: &Symbol,
        namespace: Namespace,
        phase: Phase,
    ) -> LargestCandidates<'t> {
        let mut largest = LargestCandidates::from(self.table.uses);
        let key = (symbol.shared_name(), namespace);
        let viewpoint = Viewpoint::new(symbol.scopes(), phase);
        self.visit_visible_named(viewpoint, &key, &mut |entry| largest.consider(entry));
        largest
    }

    pub fn hides_a_macro(
        &self,
        symbol: &Symbol,
        phase: Phase,
        is_macro: impl Fn(BindingId) -> bool,
    ) -> bool {
        let mut largest = 0;
        let mut smallest_macro = None;
        let key = (symbol.shared_name(), Namespace::Value);
        let viewpoint = Viewpoint::new(symbol.scopes(), phase);
        self.visit_visible_named(viewpoint, &key, &mut |entry| {
            let size = entry.scopes().len();
            largest = largest.max(size);
            if is_macro(entry.binding()) {
                smallest_macro = Some(smallest_macro.unwrap_or(usize::MAX).min(size));
            }
        });
        smallest_macro.is_some_and(|size| size < largest)
    }

    pub fn use_of(&self, name: Rc<str>, scopes: &ScopeSet, binding: BindingId) -> Option<bool> {
        let mut used = None;
        let viewpoint = Viewpoint::new(scopes, Phase::CompileTime);
        for namespace in Namespace::IMPORTED {
            if used == Some(true) {
                break;
            }
            let key = (Rc::clone(&name), namespace);
            self.visit_visible_named(viewpoint, &key, &mut |entry| {
                if entry.binding() == binding {
                    let marked = entry.use_mark().is_marked();
                    used = Some(used.unwrap_or(false) || marked);
                }
            });
        }
        used
    }

    fn named_within(
        &self,
        scopes: &ScopeSet,
        namespace: Namespace,
        lengths: RangeInclusive<usize>,
    ) -> Vec<&'t str> {
        let own = self.table.indexes.named_within(namespace, lengths.clone());
        let mut names: Vec<&'t str> = own.collect();
        let prelude = self.table.prelude.named_within(scopes, namespace, lengths);
        names.extend(prelude.map(|name| -> &'t str { name }));
        names.sort_unstable();
        names.dedup();
        names
    }

    fn bindings_named(
        &self,
        symbol: &Symbol,
        namespace: Namespace,
        phase: Phase,
    ) -> Vec<BindingId> {
        let mut bindings = Vec::new();
        let key = (symbol.shared_name(), namespace);
        let viewpoint = Viewpoint::new(symbol.scopes(), phase);
        self.visit_visible_named(viewpoint, &key, &mut |entry| bindings.push(entry.binding()));
        bindings
    }

    fn qualified_entries(
        &self,
        last_segment: &Symbol,
        namespace: Namespace,
        phase: Phase,
    ) -> Vec<&'t NameEntry> {
        let mut visible = Vec::new();
        let viewpoint = Viewpoint::new(last_segment.scopes(), phase);
        let own = self
            .table
            .indexes
            .ending_in(last_segment.shared_name(), namespace);
        let prelude = self
            .table
            .prelude
            .qualified_ending_in(last_segment.shared_name(), namespace);
        for name in own.iter().chain(prelude) {
            let key = (Rc::clone(name), namespace);
            self.visit_visible_named(viewpoint, &key, &mut |entry| visible.push(entry));
        }
        visible
    }

    #[inline(always)]
    fn visit_visible_named(
        &self,
        viewpoint: Viewpoint<'_>,
        key: &(Rc<str>, Namespace),
        visit: &mut impl FnMut(&'t NameEntry),
    ) {
        let Viewpoint { scopes, phase } = viewpoint;
        self.visit_entries_named(scopes, key, &mut |entries| {
            entries.visit_visible(scopes, phase, &mut *visit);
        });
    }

    #[inline(always)]
    fn visit_entries_named(
        &self,
        scopes: &ScopeSet,
        key: &(Rc<str>, Namespace),
        visit: &mut impl FnMut(&'t NameEntries),
    ) {
        if let Some(own) = self.table.entries.get(key) {
            visit(own);
        }
        let (name, namespace) = key;
        let key = NameKey::new(name, *namespace);
        self.table
            .prelude
            .visit_entries_seen_from(scopes, key, visit);
    }
}

#[derive(Clone, Copy)]
struct Viewpoint<'s> {
    scopes: &'s ScopeSet,
    phase: Phase,
}

impl<'s> Viewpoint<'s> {
    #[inline(always)]
    fn new(scopes: &'s ScopeSet, phase: Phase) -> Self {
        Self { scopes, phase }
    }
}

pub struct NearbyNames<'t, 's> {
    names: VisibleNames<'t>,
    symbol: &'s Symbol,
    namespace: Namespace,
    phase: Phase,
}

impl<'t> NearbyNames<'t, '_> {
    pub fn closest(&self, accepts: impl Fn(&str, BindingId) -> bool) -> Option<&'t str> {
        let target = self.symbol.name();
        let lengths = SimilarName::lengths_near(target);
        let candidates = (self.names).named_within(self.symbol.scopes(), self.namespace, lengths);
        SimilarName::closest_accepted(target, candidates, |name| self.sees(name, &accepts))
    }

    fn sees(&self, name: &str, accepts: impl Fn(&str, BindingId) -> bool) -> bool {
        let named = Symbol::with_scopes(name, self.symbol.scopes().clone());
        let bindings = self
            .names
            .bindings_named(&named, self.namespace, self.phase);
        bindings.into_iter().any(|binding| accepts(name, binding))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::super::binding_table::tests::World;
    use super::super::imported_names::tests::ImportFixture;
    use super::super::{Phase, Scope, ScopeSet};
    use crate::core::{BindingId, Namespace};

    struct NamesFixture {
        world: World,
    }

    impl NamesFixture {
        fn new() -> Self {
            Self {
                world: World::new(),
            }
        }

        fn world(&mut self) -> &mut World {
            &mut self.world
        }

        fn closest(
            &self,
            misspelled: &str,
            scopes: &[Scope],
            lookup: (Namespace, Phase),
        ) -> Option<&str> {
            let symbol = World::symbol(misspelled, scopes);
            let (namespace, phase) = lookup;
            let names = self.world.table.visible_names();
            names.nearby(&symbol, namespace, phase).closest(|_, _| true)
        }

        fn visible(&self, scopes: &[Scope], namespace: Namespace, phase: Phase) -> Vec<BindingId> {
            let mut visible =
                self.world
                    .table
                    .visible_names()
                    .bindings(&ScopeSet::of(scopes), namespace, phase);
            visible.sort();
            visible
        }

        fn qualified_ending_in(
            &self,
            last_segment: &str,
            scopes: &[Scope],
            phase: Phase,
        ) -> Vec<BindingId> {
            let mut found = self
                .world
                .table
                .visible_names()
                .qualified_entries_ending_in(
                    &World::symbol(last_segment, scopes),
                    Namespace::Value,
                    phase,
                )
                .bindings();
            found.sort();
            found
        }
    }

    #[test]
    fn a_saved_type_name_is_suggested_in_the_type_namespace_only() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        fixture.world().define_type("saved", &[scope]);
        fixture.world().save_names();
        let runtime_type = (Namespace::Type, Phase::Runtime);
        assert_eq!(
            fixture.closest("savd", &[scope], runtime_type),
            Some("saved")
        );
        let runtime_value = (Namespace::Value, Phase::Runtime);
        assert_eq!(fixture.closest("savd", &[scope], runtime_value), None);
    }

    #[test]
    fn a_saved_name_is_suggested_beside_the_programs_own() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        fixture.world().define("saved", &[scope], Phase::Runtime);
        fixture.world().save_names();
        fixture.world().define("owned", &[scope], Phase::Runtime);
        let runtime_value = (Namespace::Value, Phase::Runtime);
        assert_eq!(
            fixture.closest("savd", &[scope], runtime_value),
            Some("saved")
        );
        assert_eq!(
            fixture.closest("ownd", &[scope], runtime_value),
            Some("owned")
        );
    }

    #[test]
    fn a_name_kept_when_another_is_forgotten_is_still_suggested() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        fixture.world().define("kept", &[scope], Phase::Runtime);
        let gone = fixture.world().define("gone", &[scope], Phase::Runtime);
        fixture.world().table.forget(|binding| binding == gone);
        let runtime_value = (Namespace::Value, Phase::Runtime);
        assert_eq!(
            fixture.closest("kpt", &[scope], runtime_value),
            Some("kept")
        );
        assert_eq!(fixture.closest("gon", &[scope], runtime_value), None);
    }

    #[test]
    fn a_saved_binding_is_visible_beside_the_programs_own() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        let saved = fixture.world().define_type("saved", &[scope]);
        fixture.world().save_names();
        let own = fixture.world().define_type("own", &[scope]);
        assert_eq!(
            fixture.visible(&[scope], Namespace::Type, Phase::Runtime),
            [saved, own]
        );
    }

    #[test]
    fn a_type_lookup_sees_only_the_programs_own_type_bindings() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        fixture.world().define("shape", &[scope], Phase::Runtime);
        let shape_type = fixture.world().define_type("shape", &[scope]);
        assert_eq!(
            fixture.visible(&[scope], Namespace::Type, Phase::Runtime),
            [shape_type]
        );
    }

    #[test]
    fn a_saved_qualified_name_is_found_by_its_last_segment() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        let saved = fixture
            .world()
            .define("option/some", &[scope], Phase::Runtime);
        fixture.world().save_names();
        assert_eq!(
            fixture.qualified_ending_in("some", &[scope], Phase::Runtime),
            [saved]
        );
    }

    #[test]
    fn a_qualified_binding_is_found_by_its_last_segment() {
        let mut fixture = NamesFixture::new();
        let module = fixture.world().scope();
        let world = fixture.world();
        let circle = world.define("shape/circle", &[module], Phase::Runtime);
        let nested = world.define("geometry/shape/circle", &[module], Phase::Runtime);
        world.define("circle", &[module], Phase::Runtime);
        world.define("shape/square", &[module], Phase::Runtime);
        assert_eq!(
            fixture.qualified_ending_in("circle", &[module], Phase::Runtime),
            [circle, nested]
        );
    }

    #[test]
    fn a_qualified_binding_outside_the_reference_scopes_is_not_found() {
        let mut fixture = NamesFixture::new();
        let (module, inner) = (fixture.world().scope(), fixture.world().scope());
        fixture
            .world()
            .define("shape/circle", &[module, inner], Phase::Runtime);
        assert_eq!(
            fixture.qualified_ending_in("circle", &[module], Phase::Runtime),
            []
        );
    }

    #[test]
    fn a_qualified_name_in_another_namespace_is_not_found() {
        let mut fixture = NamesFixture::new();
        let module = fixture.world().scope();
        fixture.world().define_type("shape/circle", &[module]);
        assert_eq!(
            fixture.qualified_ending_in("circle", &[module], Phase::Runtime),
            []
        );
    }

    #[test]
    fn a_qualified_name_bound_twice_finds_each_binding_once() {
        let mut fixture = NamesFixture::new();
        let (module, inner) = (fixture.world().scope(), fixture.world().scope());
        let world = fixture.world();
        let outer = world.define("shape/circle", &[module], Phase::Runtime);
        let shadow = world.define("shape/circle", &[module, inner], Phase::Runtime);
        assert_eq!(
            fixture.qualified_ending_in("circle", &[module, inner], Phase::Runtime),
            [outer, shadow]
        );
    }

    #[test]
    fn a_compile_time_name_is_suggested_only_for_a_compile_time_lookup() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        fixture
            .world()
            .define("helper", &[scope], Phase::CompileTime);
        let compile_time = (Namespace::Value, Phase::CompileTime);
        assert_eq!(
            fixture.closest("helpr", &[scope], compile_time),
            Some("helper")
        );
        let runtime = (Namespace::Value, Phase::Runtime);
        assert_eq!(fixture.closest("helpr", &[scope], runtime), None);
    }

    #[test]
    fn a_compile_time_binding_is_visible_only_to_a_compile_time_lookup() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        let helper = fixture
            .world()
            .define("helper", &[scope], Phase::CompileTime);
        assert_eq!(
            fixture.visible(&[scope], Namespace::Value, Phase::CompileTime),
            [helper]
        );
        assert!(
            fixture
                .visible(&[scope], Namespace::Value, Phase::Runtime)
                .is_empty()
        );
    }

    #[test]
    fn a_compile_time_qualified_binding_is_found_only_by_a_compile_time_lookup() {
        let mut fixture = NamesFixture::new();
        let scope = fixture.world().scope();
        let helper = fixture
            .world()
            .define("tools/helper", &[scope], Phase::CompileTime);
        assert_eq!(
            fixture.qualified_ending_in("helper", &[scope], Phase::CompileTime),
            [helper]
        );
        assert!(
            fixture
                .qualified_ending_in("helper", &[scope], Phase::Runtime)
                .is_empty()
        );
    }

    #[test]
    fn own_entries_are_visited_before_the_shared_prelude_entries() {
        let mut fixture = ImportFixture::new();
        let body = fixture.world.scope();
        let own = BindingId::from_index(20);
        let written = World::symbol("map", &[fixture.module, body]);
        let table = &mut fixture.world.table;
        let bound = table.bind(&written, Namespace::Value, own, Phase::Runtime);
        assert_eq!(bound, Ok(()));
        let key = (Rc::from("map"), Namespace::Value);
        let mut holds_own = Vec::new();
        table
            .visible_names()
            .visit_entries_named(written.scopes(), &key, &mut |entries| {
                holds_own.push(entries.holds(own));
            });
        assert_eq!(holds_own, [true, false]);
    }

    #[test]
    fn a_larger_entry_visited_before_a_smaller_macro_hides_it() {
        let mut world = World::new();
        let (left, right, module) = (world.scope(), world.scope(), world.scope());
        world.define("x", &[left, right], Phase::Runtime);
        let hidden = world.define("x", &[module], Phase::Runtime);
        let written = World::symbol("x", &[left, right, module]);
        let names = world.table.visible_names();
        assert!(names.hides_a_macro(&written, Phase::Runtime, |binding| binding == hidden));
    }

    #[test]
    fn a_larger_entry_visited_after_a_smaller_macro_hides_it() {
        let mut world = World::new();
        let (module, inner) = (world.scope(), world.scope());
        let hidden = world.define("x", &[module], Phase::Runtime);
        world.define("x", &[module, inner], Phase::Runtime);
        let written = World::symbol("x", &[module, inner]);
        let names = world.table.visible_names();
        assert!(names.hides_a_macro(&written, Phase::Runtime, |binding| binding == hidden));
    }

    #[test]
    fn a_hidden_entry_that_binds_no_macro_hides_no_macro() {
        let mut world = World::new();
        let (module, inner) = (world.scope(), world.scope());
        let hidden = world.define("x", &[module], Phase::Runtime);
        world.define("x", &[module, inner], Phase::Runtime);
        let written = World::symbol("x", &[module, inner]);
        let names = world.table.visible_names();
        assert!(!names.hides_a_macro(&written, Phase::Runtime, |binding| binding != hidden));
    }
}
