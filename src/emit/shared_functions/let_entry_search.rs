use rustc_hash::FxHashMap;

use super::held_functions::HeldFunctions;
use super::let_entries::LetEntries;
use super::shared_annotations::SharedAnnotations;
use super::shared_let::SharedLet;
use super::type_places::TypePlaces;
use super::written_functions::WrittenFunctions;
use crate::core::{BindingId, ReferenceKind};
use crate::emit::plan::EmitPlan;
use crate::types::{
    Borrow, SyntheticTemplate, Type, TypedArgument, TypedAssignment, TypedBinder, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct LetEntrySearch<'a> {
    program: &'a TypedProgram,
    functions: WrittenFunctions<'a>,
    lets: FxHashMap<BindingId, LetEntries<'a>>,
    updated: FxHashMap<BindingId, BindingId>,
}

impl<'a> LetEntrySearch<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            functions: WrittenFunctions::new(program, plan),
            lets: FxHashMap::default(),
            updated: FxHashMap::default(),
        }
    }

    pub(super) fn shared_lets(
        mut self,
        definition: &'a TypedExpr,
    ) -> FxHashMap<BindingId, SharedLet> {
        for (binder, value) in definition.let_bindings() {
            self.begin(binder, value);
        }
        if !self.lets.is_empty() {
            self.read(definition);
        }
        let annotations = SharedAnnotations::new(self.program);
        (self.lets.iter())
            .filter_map(|(binding, entries)| Some((*binding, entries.shared_let(&annotations)?)))
            .collect()
    }

    fn begin(&mut self, binder: &'a TypedBinder, value: &TypedExpr) {
        if binder.annotated || !binder.ty.holds_function() {
            return;
        }
        let value = value.let_block_value().unwrap_or(value);
        if let Some(origin) = self.updated_let(value) {
            self.updated.insert(binder.binding, origin);
        } else if SharedAnnotations::new(self.program).can_annotate(&binder.ty)
            && let Some(held) = self.functions.of(value)
        {
            (self.lets).insert(binder.binding, LetEntries::beginning(&binder.ty, held));
        }
    }

    fn updated_let(&self, value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Assoc(base, ..) => self.origin(base),
            _ => None,
        }
    }

    fn origin(&self, updated: &TypedExpr) -> Option<BindingId> {
        match &updated.kind {
            TypedExprKind::Assoc(base, ..) => self.origin(base),
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                Some(self.updated.get(local).copied().unwrap_or(*local))
            }
            _ => None,
        }
    }

    fn read(&mut self, expr: &TypedExpr) {
        for child in expr.children() {
            self.read(child);
        }
        match &expr.kind {
            TypedExprKind::Assign(assignment) => self.assignment(assignment),
            TypedExprKind::Assoc(base, path, item) => {
                let held = self.functions.of(item);
                self.enter(base, held.and_then(|held| TypePlaces::at_path(path, held)));
            }
            TypedExprKind::Call(callee, arguments) => self.call(callee, arguments),
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => self.enter(place, None),
            _ => {}
        }
    }

    fn assignment(&mut self, assignment: &TypedAssignment) {
        let place = &assignment.place().value;
        let value = &assignment.value().value;
        let updated = self.origin(value);
        if updated.is_some() && updated == self.origin(place) {
            return;
        }
        let held = self.functions.of(value);
        self.enter(
            place,
            held.and_then(|held| TypePlaces::at_path(&assignment.path, held)),
        );
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &callee.kind
            && SyntheticTemplate::stores_item(template)
            && let [vector, item] = arguments
        {
            let held = (self.functions.of(&item.value)).and_then(TypePlaces::in_element);
            self.enter(&vector.value, held);
        } else if self.may_store_a_function(callee) {
            (arguments.iter())
                .filter(|argument| argument.borrow == Borrow::Mutable)
                .for_each(|argument| self.enter(&argument.value, None));
        }
    }

    fn may_store_a_function(&self, callee: &TypedExpr) -> bool {
        let is_template = self.program.templates.borrows.is_template(callee);
        let mut parameters = (callee.ty.parameters().unwrap_or_default().iter())
            .filter(|parameter| !matches!(parameter, Type::Mut(..)));
        !is_template || parameters.any(Type::holds_function)
    }

    fn enter(&mut self, place: &TypedExpr, held: Option<HeldFunctions>) {
        if let Some(origin) = self.origin(place)
            && let Some(entries) = self.lets.get_mut(&origin)
        {
            entries.enter(held);
        }
    }
}
