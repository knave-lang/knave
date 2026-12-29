use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::call_sites::CallSites;
use crate::core::{BindingId, RustTemplate};
use crate::modules::ModuleSources;
use crate::run::node::{Function, LinkedProgram};
use crate::source::Span;
use crate::types::{
    DefinitionEntry, DefinitionTable, Destructors, TypedDefinition, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub struct Links<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    globals: FxHashMap<BindingId, Global>,
    functions: Vec<Option<Function>>,
    constants: Vec<Option<Function>>,
    pending: Vec<PendingDefinition<'p>>,
    destroyed: Rc<FxHashSet<BindingId>>,
}

#[derive(Clone)]
pub enum Global {
    Function(usize),
    Constant(usize),
    Template(Rc<RustTemplate>),
}

pub struct PendingDefinition<'p> {
    pub definition: &'p TypedDefinition,
    pub global: Global,
    pub sites: CallSites,
}

impl<'p> Links<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            globals: FxHashMap::default(),
            functions: Vec::new(),
            constants: Vec::new(),
            pending: Vec::new(),
            destroyed: Rc::new(Destructors::new(program.declarations.traits()).types()),
        }
    }

    pub fn global(&mut self, binding: BindingId, reached_from: Span) -> Option<Global> {
        if let Some(global) = self.globals.get(&binding) {
            return Some(global.clone());
        }
        let entry = self.definitions.entry(binding)?;
        let global = self.reserved(entry.definition);
        self.globals.insert(binding, global.clone());
        self.pending.push(PendingDefinition {
            definition: entry.definition,
            global: global.clone(),
            sites: self.sites(entry, reached_from),
        });
        Some(global)
    }

    pub fn destroyed_types(&self) -> Rc<FxHashSet<BindingId>> {
        Rc::clone(&self.destroyed)
    }

    pub fn next_pending(&mut self) -> Option<PendingDefinition<'p>> {
        self.pending.pop()
    }

    pub fn add_function(&mut self, linked: Function) -> usize {
        self.functions.push(Some(linked));
        self.functions.len() - 1
    }

    pub fn link(&mut self, global: &Global, linked: Function) {
        match global {
            Global::Function(function) => self.functions[*function] = Some(linked),
            Global::Constant(constant) => self.constants[*constant] = Some(linked),
            Global::Template(_) => unreachable!("a template links at each use"),
        }
    }

    pub fn into_program(self, entry: usize) -> LinkedProgram {
        LinkedProgram {
            entry,
            functions: self.functions.into_iter().flatten().collect(),
            constants: self.constants.into_iter().flatten().collect(),
        }
    }

    fn reserved(&mut self, definition: &TypedDefinition) -> Global {
        match &definition.value.kind {
            TypedExprKind::Fn(_) => {
                self.functions.push(None);
                Global::Function(self.functions.len() - 1)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Global::Template(Rc::clone(template)),
            _ => {
                self.constants.push(None);
                Global::Constant(self.constants.len() - 1)
            }
        }
    }

    fn sites(&self, entry: DefinitionEntry<'p>, reached_from: Span) -> CallSites {
        let in_prelude = (self.program.modules.iter())
            .any(|module| module.id == entry.module && ModuleSources::is_prelude(&module.path));
        if in_prelude {
            CallSites::in_prelude(reached_from)
        } else {
            CallSites::in_user_module(entry.definition.span, reached_from)
        }
    }
}
