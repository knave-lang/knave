use rustc_hash::FxHashSet;

use crate::core::{BindingId, BindingKind, ModuleId, Namespace};
use crate::expand::ExpansionTables;
use crate::expand::bindings::Bindings;
use crate::expand::module_body::PendingItem;
use crate::reader::{Form, FormKind, Symbol};
use crate::scope::Phase;

pub(in crate::expand) struct AttachedSubjects<'t> {
    bindings: Bindings<'t>,
    tables: &'t ExpansionTables,
    module: ModuleId,
}

impl<'t> AttachedSubjects<'t> {
    const TRAIT_AND_IMPLEMENTOR: usize = 2;

    pub(in crate::expand) fn new(tables: &'t ExpansionTables, module: ModuleId) -> Self {
        Self {
            bindings: Bindings::new(&tables.table, &tables.bindings, Phase::Runtime),
            tables,
            module,
        }
    }

    pub(in crate::expand) fn of(&self, item: &PendingItem) -> Vec<BindingId> {
        match item {
            PendingItem::Signature(form) => self.signed(Self::parts(form)).into_iter().collect(),
            PendingItem::Derive(form) => self.deriving(Self::parts(form)),
            PendingItem::Impl(_, form) => self.implemented(Self::parts(form)),
            _ => Vec::new(),
        }
    }

    fn parts(form: &Form) -> &[Form] {
        form.as_list()
            .and_then(<[Form]>::split_first)
            .map_or(&[], |(_, parts)| parts)
    }

    fn signed(&self, parts: &[Form]) -> Option<BindingId> {
        let direct = parts.iter().filter_map(Form::as_symbol);
        let mut written = direct.chain(Self::symbols_in(parts));
        written.find_map(|symbol| {
            let binding = self.bindings.lookup(symbol, Namespace::Value).bound()?;
            self.is_function_of_the_module(binding).then_some(binding)
        })
    }

    fn is_function_of_the_module(&self, binding: BindingId) -> bool {
        matches!(
            self.kind(binding),
            BindingKind::Global(owner) | BindingKind::Macro(owner) if owner == self.module
        )
    }

    fn deriving(&self, parts: &[Form]) -> Vec<BindingId> {
        let mut named = self.named_types(Self::symbols_in(parts));
        named.retain(|binding| {
            matches!(
                self.kind(*binding),
                BindingKind::Struct(owner) | BindingKind::Enum(owner) if owner == self.module
            )
        });
        named
    }

    fn implemented(&self, parts: &[Form]) -> Vec<BindingId> {
        let mut heads = FxHashSet::default();
        let mut subjects = Vec::new();
        for part in parts {
            let Some(head) = self.type_head(part) else {
                continue;
            };
            if part.as_symbol().is_some() || heads.len() < Self::TRAIT_AND_IMPLEMENTOR {
                subjects.extend(self.named_types(Self::symbols_in(std::slice::from_ref(part))));
            }
            heads.insert(head);
        }
        if !subjects.iter().any(|subject| self.is_trait(*subject)) {
            subjects.extend(self.implemented_methods(parts));
        }
        subjects
    }

    fn is_trait(&self, binding: BindingId) -> bool {
        matches!(self.kind(binding), BindingKind::Trait(_))
    }

    fn implemented_methods(&self, parts: &[Form]) -> Vec<BindingId> {
        let heads = parts
            .iter()
            .filter_map(|part| part.as_list()?.first()?.as_symbol());
        let named = heads.filter_map(|head| self.bindings.lookup(head, Namespace::Value).bound());
        named
            .filter(|binding| self.is_trait_method(*binding))
            .collect()
    }

    fn is_trait_method(&self, binding: BindingId) -> bool {
        let mut methods = self
            .tables
            .trait_methods
            .values()
            .flat_map(|of| &of.methods);
        methods.any(|(method, _)| *method == binding)
    }

    fn type_head(&self, part: &Form) -> Option<BindingId> {
        let head = (part.as_list()).map_or(Some(part), <[Form]>::first)?;
        let head = self.bindings.lookup(head.as_symbol()?, Namespace::Type);
        head.bound()
    }

    fn named_types<'f>(&self, symbols: impl IntoIterator<Item = &'f Symbol>) -> Vec<BindingId> {
        let symbols = symbols.into_iter();
        symbols
            .filter_map(|symbol| self.bindings.lookup(symbol, Namespace::Type).bound())
            .collect()
    }

    fn symbols_in(parts: &[Form]) -> Vec<&Symbol> {
        let mut symbols = Vec::new();
        for part in parts {
            match part.kind() {
                FormKind::Symbol(symbol) => symbols.push(symbol),
                FormKind::List(items) => symbols.extend(Self::symbols_in(items)),
                FormKind::Number(_) | FormKind::String(_) => {}
            }
        }
        symbols
    }

    fn kind(&self, binding: BindingId) -> BindingKind {
        self.tables.bindings.get(binding).kind()
    }
}
