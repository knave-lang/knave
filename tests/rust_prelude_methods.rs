use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

use knave::emit::{RustMethodWords, RustPreludeMethods};

struct InstalledRust {
    folder: PathBuf,
}

impl InstalledRust {
    const CRATE_NAME: &str = "installed_rust";
    const PRELUDE: &str = "#[doc(inline)]\npub use std::prelude::rust_2024::*;\n";
    const PRIMITIVE_PAGES: &str =
        "#![feature(rustc_attrs, rustdoc_internals)]\n#![allow(internal_features)]\n";
    const MODULES: &str = "\
        any array ascii borrow boxed cell char collections env error ffi fmt fs hash io \
        iter net num ops option path pin process ptr rc result slice str string sync \
        task thread time vec";
    const PRIMITIVES: &str = "\
        bool char f32 f64 i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize";
    const TRAIT_PAGE_PREFIX: &str = "trait.";
    const PAGE_SUFFIX: &str = ".html";

    fn prelude() -> Self {
        Self::documented("prelude", Self::PRELUDE)
    }

    fn library() -> Self {
        let modules = (Self::MODULES.split_whitespace())
            .map(|module| format!("#[doc(inline)]\npub use std::{module};\n"));
        let primitives = (Self::PRIMITIVES.split_whitespace()).map(|primitive| {
            format!("#[rustc_doc_primitive = \"{primitive}\"]\nmod {primitive}_methods {{}}\n")
        });
        let reexports: String = modules.chain(primitives).collect();
        Self::documented("library", &format!("{}{reexports}", Self::PRIMITIVE_PAGES))
    }

    fn documented(name: &str, source: &str) -> Self {
        let folder =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", process::id()));
        fs::create_dir_all(&folder).expect("the test folder is writable");
        let rust = Self { folder };
        rust.write_pages(source);
        rust
    }

    fn write_pages(&self, source_text: &str) {
        let source = self.folder.join("reexports.rs");
        fs::write(&source, source_text).expect("the test folder is writable");
        let output = Command::new("rustdoc")
            .args(["--edition", "2024", "--crate-name", Self::CRATE_NAME])
            .args(["-Z", "unstable-options", "--document-hidden-items"])
            .arg("--out-dir")
            .arg(&self.folder)
            .arg(&source)
            .env("RUSTC_BOOTSTRAP", "1")
            .output()
            .expect("rustdoc starts");
        assert!(
            output.status.success(),
            "rustdoc fails:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn trait_methods(&self) -> BTreeSet<(String, String)> {
        self.page_paths()
            .iter()
            .filter_map(|path| Some((Self::documented_trait(path)?, path)))
            .flat_map(|(trait_name, path)| {
                MethodPage::read(path)
                    .receiver_methods()
                    .into_iter()
                    .map(move |method| (trait_name.clone(), method))
            })
            .collect()
    }

    fn method_names(&self) -> BTreeSet<String> {
        (self.page_paths().iter())
            .flat_map(|path| MethodPage::read(path).receiver_methods())
            .collect()
    }

    fn page_paths(&self) -> Vec<PathBuf> {
        Self::pages_under(&self.folder.join(Self::CRATE_NAME))
    }

    fn pages_under(folder: &Path) -> Vec<PathBuf> {
        fs::read_dir(folder)
            .expect("rustdoc writes a folder for each module")
            .map(|entry| entry.expect("a page that rustdoc wrote is listed").path())
            .flat_map(|path| match path.is_dir() {
                true => Self::pages_under(&path),
                false => vec![path],
            })
            .filter(|path| path.to_string_lossy().ends_with(Self::PAGE_SUFFIX))
            .collect()
    }

    fn documented_trait(path: &Path) -> Option<String> {
        path.file_name()?
            .to_str()?
            .strip_prefix(Self::TRAIT_PAGE_PREFIX)?
            .strip_suffix(Self::PAGE_SUFFIX)
            .map(String::from)
    }
}

impl Drop for InstalledRust {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

struct MethodPage {
    html: String,
}

impl MethodPage {
    const SECTION_START: &str = "<section id=\"";
    const METHOD_ID_PREFIXES: [&str; 2] = ["tymethod.", "method."];
    const SIGNATURE_START: &str = "<h4 class=\"code-header\">";
    const SIGNATURE_END: &str = "</h4>";
    const ESCAPED_AMPERSAND: &str = "&amp;";
    const RECEIVER: &str = "self";

    fn read(path: &Path) -> Self {
        let html = fs::read_to_string(path).expect("a page that rustdoc wrote reads");
        Self { html }
    }

    fn receiver_methods(&self) -> Vec<String> {
        self.html
            .split(Self::SECTION_START)
            .filter_map(Self::method_section)
            .filter(|(_, section)| section.contains(Self::SIGNATURE_START))
            .filter(|(name, section)| Self::takes_a_receiver(name, section))
            .map(|(name, _)| name.to_string())
            .collect()
    }

    fn method_section(section: &str) -> Option<(&str, &str)> {
        let (id, rest) = section.split_once('"')?;
        let name = Self::METHOD_ID_PREFIXES
            .iter()
            .find_map(|prefix| id.strip_prefix(prefix))?;
        let name = name.split('-').next()?;
        Some((name, rest))
    }

    fn takes_a_receiver(name: &str, section: &str) -> bool {
        let signature = Self::signature(section);
        let (_, after_name) = signature
            .split_once(&format!("fn {name}"))
            .expect("a method's signature holds its name");
        let (_, parameters) = after_name
            .split_once('(')
            .expect("a method's signature holds its parameters");
        parameters
            .split([',', ':', ')'])
            .next()
            .and_then(|parameter| parameter.split_whitespace().last())
            .is_some_and(|word| word.trim_start_matches(Self::ESCAPED_AMPERSAND) == Self::RECEIVER)
    }

    fn signature(section: &str) -> String {
        let (_, header) = section
            .split_once(Self::SIGNATURE_START)
            .expect("a method's section holds its signature");
        let (signature, _) = header
            .split_once(Self::SIGNATURE_END)
            .expect("a method's signature ends");
        Self::without_tags(signature)
    }

    fn without_tags(html: &str) -> String {
        html.split('<')
            .map(|piece| piece.split_once('>').map_or(piece, |(_, text)| text))
            .collect()
    }
}

#[test]
fn the_listed_methods_are_the_receiver_methods_of_the_installed_rust_prelude() {
    let listed: BTreeSet<(String, String)> = RustPreludeMethods::with_traits()
        .map(|(trait_name, method)| (trait_name.to_string(), method.to_string()))
        .collect();
    let installed = InstalledRust::prelude().trait_methods();
    let missing: Vec<_> = installed.difference(&listed).collect();
    let extra: Vec<_> = listed.difference(&installed).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "`RustPreludeMethods` misses {missing:?} and holds {extra:?}, which Rust does not have"
    );
}

#[test]
fn each_method_of_several_words_that_rust_has_begins_with_a_listed_word() {
    let methods = InstalledRust::library().method_names();
    let missing: Vec<_> = (methods.iter())
        .filter(|method| method.trim_start_matches('_').contains('_'))
        .filter(|method| !RustMethodWords::begin(method.trim_start_matches('_')))
        .collect();
    assert!(methods.contains("push_str") && methods.contains("wrapping_add"));
    assert!(
        missing.is_empty(),
        "`RustMethodWords` misses the first word of {missing:?}"
    );
}
