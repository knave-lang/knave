use std::collections::{BTreeMap, BTreeSet};
use std::mem::needs_drop;
use std::path::PathBuf;

use rustc_hash::FxHashMap;

use super::{Expander, Program};
use crate::core::{BindingId, ItemKind, ModulePath, RustDrop};
use crate::expand::FixtureRuntime;
use crate::modules::ModuleSources;
use crate::source::SourceMap;

struct PreludeDropAudit;

impl PreludeDropAudit {
    const PROBES: [(&str, fn()); 15] = [
        ("vec", Self::changes_text_that_a_vec_holds),
        ("sorted-map", Self::changes_text_that_a_sorted_map_holds),
        ("hash-map", Self::changes_text_that_a_hash_map_holds),
        ("box", Self::changes_text_that_a_box_holds),
        ("slice", Self::changes_text_that_a_slice_holds),
        ("option", Self::changes_text_that_an_option_holds),
        ("result", Self::changes_text_that_a_result_holds),
        ("pair", Self::changes_text_that_a_pair_holds),
        ("fmt-result", Self::needs_no_drop::<std::fmt::Result>),
        ("formatter", Self::needs_no_drop::<std::fmt::Formatter<'_>>),
        ("stdin", Self::needs_no_drop::<std::io::Stdin>),
        (
            "parse-bool-error",
            Self::needs_no_drop::<std::str::ParseBoolError>,
        ),
        (
            "parse-char-error",
            Self::needs_no_drop::<std::char::ParseCharError>,
        ),
        (
            "parse-int-error",
            Self::needs_no_drop::<std::num::ParseIntError>,
        ),
        (
            "parse-float-error",
            Self::needs_no_drop::<std::num::ParseFloatError>,
        ),
    ];

    fn changes_text_that_a_vec_holds() {
        let mut text = String::from("a");
        let _holder: Vec<&String> = vec![&text];
        text.push('b');
    }

    fn changes_text_that_a_sorted_map_holds() {
        let mut text = String::from("a");
        let _holder: BTreeMap<&String, &String> = BTreeMap::from([(&text, &text)]);
        text.push('b');
    }

    fn changes_text_that_a_hash_map_holds() {
        let mut text = String::from("a");
        let _holder: FxHashMap<&String, &String> = FxHashMap::from_iter([(&text, &text)]);
        text.push('b');
    }

    fn changes_text_that_a_box_holds() {
        let mut text = String::from("a");
        let _holder: Box<&String> = Box::new(&text);
        text.push('b');
    }

    fn changes_text_that_a_slice_holds() {
        let mut text = String::from("a");
        let _holder: Box<[&String]> = Box::new([&text]);
        text.push('b');
    }

    fn changes_text_that_an_option_holds() {
        let mut text = String::from("a");
        let _holder: Option<&String> = Some(&text);
        text.push('b');
    }

    fn changes_text_that_a_result_holds() {
        let mut text = String::from("a");
        let _holder: [Result<&String, &String>; 2] = [Ok(&text), Err(&text)];
        text.push('b');
    }

    fn changes_text_that_a_pair_holds() {
        let mut text = String::from("a");
        let _holder: (&String, &String) = (&text, &text);
        text.push('b');
    }

    fn needs_no_drop<T>() {
        assert!(!needs_drop::<T>(), "{}", std::any::type_name::<T>());
    }

    fn probed_names() -> BTreeSet<String> {
        Self::PROBES
            .iter()
            .map(|(name, _)| (*name).to_string())
            .collect()
    }

    fn stated_names() -> BTreeSet<String> {
        let program = Self::empty_program();
        program
            .modules
            .iter()
            .flat_map(|module| &module.items)
            .filter_map(|item| Self::states_no_drop(&item.kind))
            .map(|binding| program.bindings.get(binding).name().to_string())
            .collect()
    }

    fn states_no_drop(kind: &ItemKind) -> Option<BindingId> {
        let (binding, drop) = match kind {
            ItemKind::RustType(declaration) => (declaration.binding, declaration.drop),
            ItemKind::Enum(binding, _, _, Some(rust), _) => (*binding, rust.drop),
            _ => return None,
        };
        (drop == RustDrop::Nothing).then_some(binding)
    }

    fn empty_program() -> Program {
        let mut sources = SourceMap::default();
        let entry = sources.add("fixture", "(defn main ())");
        let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
        Expander::new(&mut sources, module_sources, &FixtureRuntime)
            .expand(ModulePath::new("fixture"), entry)
            .expect("the source expands")
    }
}

#[test]
fn each_drop_none_row_has_a_rustc_probe() {
    assert_eq!(
        PreludeDropAudit::stated_names(),
        PreludeDropAudit::probed_names()
    );
}

#[test]
fn each_probed_rust_type_drops_nothing_of_its_own() {
    for (_, probe) in PreludeDropAudit::PROBES {
        probe();
    }
}

#[test]
fn an_io_error_has_a_drop_of_its_own() {
    assert!(needs_drop::<std::io::Error>());
}
