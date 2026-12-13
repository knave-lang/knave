use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::TypedProgram;

pub struct DirtyCensus {
    declared: ProgramFacts,
    accepted: Option<ProgramFacts>,
    observed: Option<ProgramFacts>,
    threshold: usize,
}

pub struct ProgramFacts {
    definitions: Vec<(BindingId, bool, String, usize)>,
    types: FxHashMap<BindingId, String>,
    rust: Vec<String>,
}

impl DirtyCensus {
    pub fn new(declared: &TypedProgram, rust: Option<String>, threshold: usize) -> Self {
        Self {
            declared: ProgramFacts::of(declared, rust, threshold),
            threshold,
            accepted: None,
            observed: None,
        }
    }

    pub fn accept_observed(&mut self) {
        if let Some(observed) = self.observed.take() {
            self.accepted = Some(observed);
        }
    }

    pub fn line(&mut self, stripped: &TypedProgram, rust: Option<String>, removed: &[BindingId], by_value: bool) -> String {
        let trial = ProgramFacts::of(stripped, rust, self.threshold);
        let against_declared = self.declared.difference(&trial, stripped);
        let against_accepted = self
            .accepted
            .as_ref()
            .unwrap_or(&self.declared)
            .difference(&trial, stripped);
        self.observed = Some(trial);
        let names: Vec<&str> = removed
            .iter()
            .map(|binding| stripped.bindings.get(*binding).name())
            .collect();
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|time| time.as_millis())
            .unwrap_or_default();
        format!(
            "DIRTY\tms={millis}\tremoved={}\tlast={}\tby_value={by_value}\t{against_declared}\t{}",
            removed.len(),
            names.last().copied().unwrap_or("-"),
            against_accepted.replace("\t", "\tbase_").replacen("defs=", "base_defs=", 1),
        )
    }
}

impl ProgramFacts {
    fn difference(&self, trial: &ProgramFacts, stripped: &TypedProgram) -> String {
        let theirs: FxHashMap<BindingId, &String> = trial
            .definitions
            .iter()
            .map(|(binding, _, text, _)| (*binding, text))
            .collect();
        let mut dirty = Vec::new();
        let (mut all, mut project, mut dirty_all, mut dirty_project) = (0, 0, 0, 0);
        let (mut nodes, mut dirty_nodes) = (0, 0);
        for (binding, in_project, text, size) in &self.definitions {
            all += 1;
            nodes += size;
            if *in_project {
                project += 1;
            }
            if theirs.get(binding).copied() != Some(text) {
                if let Ok(wanted) = std::env::var("KNAVE_DIRTY_DUMP")
                    && stripped.bindings.get(*binding).name() == wanted
                {
                    let _ = std::fs::write(format!("{wanted}.declared"), text);
                    let _ = std::fs::write(format!("{wanted}.trial"), theirs.get(binding).map(|t| t.as_str()).unwrap_or(""));
                    std::process::exit(3);
                }
                dirty_all += 1;
                dirty_nodes += size;
                if *in_project {
                    dirty_project += 1;
                    dirty.push(stripped.bindings.get(*binding).name().to_string());
                }
            }
        }
        let dirty_types = self
            .types
            .iter()
            .filter(|(binding, text)| trial.types.get(binding) != Some(text))
            .count();
        let (rust_items, rust_dirty) = self.rust_difference(&trial.rust);
        format!(
            "defs={all}\tproject_defs={project}\tdirty_defs={dirty_all}\tdirty_project_defs={dirty_project}\tnodes={nodes}\tdirty_nodes={dirty_nodes}\ttypes={}\tdirty_types={dirty_types}\trust_items={rust_items}\tdirty_rust_items={rust_dirty}\tdirty={}",
            self.types.len(),
            dirty.join(","),
        )
    }

    fn of(typed: &TypedProgram, rust: Option<String>, threshold: usize) -> Self {
        let definitions = typed
            .modules
            .iter()
            .flat_map(|module| {
                let in_project = module.library.is_none();
                module.definitions.iter().map(move |definition| (definition, in_project))
            })
            .map(|(definition, in_project)| {
                let body = format!("{definition:?}");
                let size = body.matches("TypedExpr {").count();
                let text = Self::fingerprint(typed, definition.binding, body, threshold);
                (definition.binding, in_project, text, size)
            })
            .collect();
        let mut types = FxHashMap::default();
        for (binding, definition) in typed.declarations.types().structs().iter() {
            let text = format!(
                "{:?}|{:?}|{:?}|{:?}|{:?}",
                definition.params, definition.fields, definition.derives, definition.derived_traits, definition.blocked
            );
            types.insert(binding, Canonical::of(&text, threshold));
        }
        for (binding, definition) in typed.declarations.types().enums().iter() {
            let variants: Vec<String> = definition
                .variants
                .iter()
                .map(|variant| format!("{}:{:?}", variant.name, variant.payload))
                .collect();
            let text = format!(
                "{:?}|{:?}|{:?}|{:?}|{:?}",
                definition.params, variants, definition.derives, definition.derived_traits, definition.blocked
            );
            types.insert(binding, Canonical::of(&text, threshold));
        }
        let rust = rust.map(|text| RustItems::of(&text)).unwrap_or_default();
        Self {
            definitions,
            types,
            rust,
        }
    }

    fn fingerprint(typed: &TypedProgram, binding: BindingId, body: String, threshold: usize) -> String {
        let mut text = body;
        for generic in Canonical::numbers(&text, "GenericId(") {
            let id = crate::types::GenericId::new(generic);
            text.push_str(&format!(
                "|GenericId({generic}):{:?}:{:?}:{:?}:{:?}",
                typed.generics.get(&id),
                typed.implied_bounds.get(&id),
                typed.literal_generics.get(&id),
                typed.associated_generics.get(&id)
            ));
        }
        let ownership = &typed.ownership;
        for local in Canonical::numbers(&text, "BindingId(") {
            let local = BindingId::from_index(local as u32);
            text.push_str(&format!(
                "|B{:?}:{:?}:{}{}{}{}",
                local,
                ownership.parameter_modes.mode(local),
                ownership.stored_function_parameters.contains(&local),
                ownership.escaping_lambdas.contains(&local),
                ownership.mutable_function_bindings.contains(&local),
                ownership.borrowing_lambdas.get(&local).map(|set| {
                    let mut sorted: Vec<_> = set.iter().collect();
                    sorted.sort();
                    format!("{sorted:?}")
                }).unwrap_or_default(),
            ));
        }
        for closure in typed.closure_types.iter().filter(|closure| closure.definition == binding) {
            text.push_str(&format!("|C{:?}", closure.ty));
        }
        Canonical::of(&text, threshold)
    }

    fn rust_difference(&self, theirs: &[String]) -> (usize, usize) {
        let mut remaining: FxHashMap<&str, usize> = FxHashMap::default();
        for item in theirs {
            *remaining.entry(item).or_default() += 1;
        }
        let mut dirty = 0;
        for item in &self.rust {
            match remaining.get_mut(item.as_str()) {
                Some(count) if *count > 0 => *count -= 1,
                _ => dirty += 1,
            }
        }
        (self.rust.len(), dirty)
    }
}

struct RustItems;

impl RustItems {
    fn of(text: &str) -> Vec<String> {
        let mut items = Vec::new();
        let mut current = String::new();
        for line in text.lines() {
            let starts_item = !line.is_empty()
                && !line.starts_with(char::is_whitespace)
                && !line.starts_with('}')
                && !line.starts_with(')')
                && !line.starts_with(']');
            if starts_item && !current.trim().is_empty() {
                items.push(std::mem::take(&mut current));
            }
            current.push_str(line);
            current.push('\n');
        }
        if !current.trim().is_empty() {
            items.push(current);
        }
        items
    }
}

struct Canonical;

impl Canonical {
    fn numbers(text: &str, prefix: &str) -> Vec<usize> {
        let mut seen = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find(prefix) {
            rest = &rest[at + prefix.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(number) = digits.parse::<usize>()
                && !seen.contains(&number)
            {
                seen.push(number);
            }
        }
        seen
    }

    fn of(text: &str, threshold: usize) -> String {
        let mut out = text.to_string();
        for prefix in ["GenericId(", "TypeVar("] {
            out = Self::renumbered(&out, prefix, 0);
        }
        Self::renumbered(&out, "BindingId(", threshold)
    }

    fn renumbered(text: &str, prefix: &str, threshold: usize) -> String {
        let mut order: FxHashMap<String, usize> = FxHashMap::default();
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(prefix) {
            out.push_str(&rest[..at + prefix.len()]);
            rest = &rest[at + prefix.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            rest = &rest[digits.len()..];
            if digits.parse::<usize>().is_ok_and(|number| number < threshold) {
                out.push_str(&digits);
                continue;
            }
            let next = order.len();
            let index = *order.entry(digits).or_insert(next);
            out.push_str(&format!("#{index}"));
        }
        out.push_str(rest);
        out
    }
}
