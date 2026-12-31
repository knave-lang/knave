use rustc_hash::FxHashSet;

use crate::core::{BindingId, BindingKind, DefinitionForm, ModuleId, Namespace};
use crate::expand::ExpansionTables;
use crate::expand::bindings::Bindings;
use crate::expand::form_records::reach_record::Attachment;
use crate::expand::form_records::written_symbols::WrittenSymbols;
use crate::expand::module_body::PendingItem;
use crate::reader::{Form, Symbol};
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

    pub(in crate::expand) fn of(&self, item: &PendingItem) -> Attachment {
        match item {
            PendingItem::Signature(form) => {
                Attachment::Named(self.signed(Self::parts(form)).into_iter().collect())
            }
            PendingItem::Impl(_, form) => self.stated_impl(Self::parts(form)),
            PendingItem::Derive(form) | PendingItem::Row(DefinitionForm::TextView, form) => {
                Attachment::TypeRow(self.types_written_in(form))
            }
            _ => Attachment::Named(Vec::new()),
        }
    }

    fn types_written_in(&self, form: &Form) -> Vec<BindingId> {
        self.named_types(WrittenSymbols::anywhere_in(Self::parts(form)))
    }

    fn parts(form: &Form) -> &[Form] {
        form.as_list()
            .and_then(<[Form]>::split_first)
            .map_or(&[], |(_, parts)| parts)
    }

    fn signed(&self, parts: &[Form]) -> Option<BindingId> {
        let direct = parts.iter().filter_map(Form::as_symbol);
        let mut written = direct.chain(WrittenSymbols::anywhere_in(parts));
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

    fn stated_impl(&self, parts: &[Form]) -> Attachment {
        let mut stated = self.trait_and_implementor(parts);
        if stated.iter().flatten().any(|name| self.is_trait(*name)) {
            return Attachment::Impl(stated);
        }
        let methods = self.implemented_methods(parts);
        let names_no_method = methods.is_empty();
        stated.push(methods);
        if names_no_method {
            Attachment::ImplOfNoKnownTrait(stated)
        } else {
            Attachment::Impl(stated)
        }
    }

    fn trait_and_implementor(&self, parts: &[Form]) -> Vec<Vec<BindingId>> {
        let mut heads = FxHashSet::default();
        let mut stated = Vec::new();
        for part in parts {
            let Some(head) = self.type_head(part) else {
                continue;
            };
            if part.as_symbol().is_some() || heads.len() < Self::TRAIT_AND_IMPLEMENTOR {
                let part = std::slice::from_ref(part);
                stated.push(self.named_types(WrittenSymbols::anywhere_in(part)));
            }
            heads.insert(head);
        }
        stated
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

    fn kind(&self, binding: BindingId) -> BindingKind {
        self.tables.bindings.get(binding).kind()
    }
}
