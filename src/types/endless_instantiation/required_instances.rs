use rustc_hash::FxHashSet;

use super::{Implementations, Instance, TypeShape};
use crate::core::BindingId;
use crate::types::obligations::Selection;
use crate::types::ty::{Bound, Type};
use crate::types::typed::TypedProgram;

pub(super) struct RequiredInstances<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
    entered: FxHashSet<(BindingId, Type)>,
    enclosing: Vec<Type>,
    found: Vec<Instance>,
}

impl<'p> RequiredInstances<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
            entered: FxHashSet::default(),
            enclosing: Vec::new(),
            found: Vec::new(),
        }
    }

    pub(super) fn of_trait(
        mut self,
        trait_binding: BindingId,
        implementor: &Type,
    ) -> Vec<Instance> {
        self.require(trait_binding, implementor);
        self.found
    }

    pub(super) fn of_object(
        mut self,
        trait_binding: BindingId,
        implementor: &Type,
    ) -> Vec<Instance> {
        self.box_as(trait_binding, implementor);
        self.found
    }

    fn box_as(&mut self, trait_binding: BindingId, implementor: &Type) {
        let Some(selected) = self.implementations.selected(trait_binding, implementor) else {
            self.require(trait_binding, implementor);
            return;
        };
        let boxed = self.implementations.boxed_methods(&selected);
        self.found.extend(boxed);
        for supertrait in self.implementations.supertraits(trait_binding) {
            self.box_as(supertrait.binding, implementor);
        }
    }

    fn require(&mut self, trait_binding: BindingId, implementor: &Type) {
        if !self.entered.insert((trait_binding, implementor.clone())) {
            return;
        }
        match self.implementations.selected(trait_binding, implementor) {
            Some(selected) => {
                self.found.extend(selected.only_method());
            }
            None => self.require_parts(trait_binding, implementor),
        }
    }

    fn require_parts(&mut self, trait_binding: BindingId, implementor: &Type) {
        let table = self.program.declarations.traits().table();
        let rows = table.rows(trait_binding);
        let selection = rows.select(&Bound::plain(trait_binding), implementor);
        let Selection::Implemented { requirements, .. } = selection else {
            return;
        };
        for required in requirements {
            self.require(required.bound.binding, &required.implementor);
        }
        if !self.outgrows_an_enclosing_type(implementor) {
            self.require_held(trait_binding, implementor);
        }
    }

    fn require_held(&mut self, trait_binding: BindingId, holder: &Type) {
        self.enclosing.push(holder.clone());
        for held in self.held_types(holder) {
            self.require(trait_binding, &held);
        }
        self.enclosing.pop();
    }

    fn outgrows_an_enclosing_type(&self, holder: &Type) -> bool {
        let size = TypeShape::of(holder).size();
        let mut enclosing = self.enclosing.iter();
        enclosing.any(|outer| outer.shares_head_with(holder) && TypeShape::of(outer).size() < size)
    }

    fn held_types(&self, holder: &Type) -> Vec<Type> {
        let Type::Named(binding, arguments) = holder else {
            return Vec::new();
        };
        let types = self.program.declarations.types();
        if let Some(declared) = types.structs().get(*binding) {
            let fields = declared.instantiated_fields(arguments).into_iter();
            return fields.map(|(_, field)| field).collect();
        }
        types
            .enums()
            .get(*binding)
            .map_or_else(Vec::new, |declared| {
                let variants = 0..declared.variants.len();
                let payloads = variants
                    .filter_map(|variant| declared.instantiated_payload(variant, arguments));
                payloads.flatten().collect()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::RequiredInstances;
    use crate::types::endless_instantiation::Implementations;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    #[test]
    fn a_struct_that_holds_a_larger_form_of_itself_ends_the_walk() {
        let typed = TypedProgramFixture::new(
            "(defstruct (tag a) :value a)
             (impl show (tag a) (write-form (self out) (write-form \"tag\" out)))
             (defstruct (nest a) :inner (vec (nest (vec a))) :tag (tag a))
             (defn main () (local nested (->nest (vec) (->tag 1))) (prn nested))",
        );
        let program = typed.program();
        let implementations = Implementations::new(program);
        let selected = program.declarations.traits().impls().iter();
        let show = selected
            .last()
            .expect("the source implements `show`")
            .trait_binding;
        let nested = &typed.last_let_value("main").ty;
        let required = RequiredInstances::new(program, &implementations).of_trait(show, nested);
        assert!(!required.is_empty());
    }
}
