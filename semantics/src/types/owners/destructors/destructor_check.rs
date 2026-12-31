use rustc_hash::FxHashSet;

use super::destructor_problems::DestructorProblems;
use super::destructor_site::DestructorSite;
use super::destructors::Destructors;
use super::trait_needed_by_body::TraitNeededByBody;
use crate::core::{BindingArena, BindingId, CopyTrait, StructDerives};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::declarations::Declarations;
use crate::types::ty::{GenericParam, NameDisplay, Type, TypeDisplay};
use crate::types::typed::TypedTraitImpl;

pub(in crate::types) struct DestructorCheck<'a> {
    declarations: &'a Declarations,
    bindings: &'a BindingArena,
    display: &'a TypeDisplay<'a>,
}

impl<'a> DestructorCheck<'a> {
    pub(in crate::types) fn new(
        declarations: &'a Declarations,
        bindings: &'a BindingArena,
        display: &'a TypeDisplay<'a>,
    ) -> Self {
        Self {
            declarations,
            bindings,
            display,
        }
    }

    pub(in crate::types) fn problems(&self) -> Diagnostics {
        Destructors::new(self.declarations.traits())
            .implementations()
            .flat_map(|destructor| self.problems_of(destructor))
            .collect()
    }

    fn problems_of(&self, destructor: &TypedTraitImpl) -> Vec<Diagnostic> {
        let Type::Named(head, arguments) = &destructor.implementor else {
            return Vec::new();
        };
        let mut problems = if Self::are_distinct_parameters(arguments) {
            self.needed_traits(destructor, *head)
        } else {
            vec![self.one_instance(destructor, *head)]
        };
        problems.extend(self.copied(destructor, *head));
        problems
    }

    fn one_instance(&self, destructor: &TypedTraitImpl, head: BindingId) -> Diagnostic {
        let every_instance: Vec<&str> = std::iter::once(self.name(head))
            .chain(self.parameters(head).iter().map(|param| &*param.name))
            .collect();
        DestructorProblems::one_instance(
            &self.site(destructor, head),
            &self.display.show(&destructor.implementor),
            &format!("({})", every_instance.join(" ")),
        )
    }

    fn parameters(&self, head: BindingId) -> &[GenericParam] {
        let types = self.declarations.types();
        let structure = types.structs().get(head).map(|structure| &structure.params);
        let parameters = structure.or_else(|| Some(&types.enums().get(head)?.params));
        parameters.map_or(&[], Vec::as_slice)
    }

    fn needed_traits(&self, destructor: &TypedTraitImpl, head: BindingId) -> Vec<Diagnostic> {
        let site = self.site(destructor, head);
        (destructor.params.iter())
            .map(|param| (param, self.traits_needed_of(param)))
            .filter(|(_, needed)| !needed.is_empty())
            .map(|(param, needed)| DestructorProblems::needs_traits(&site, &param.name, &needed))
            .collect()
    }

    fn traits_needed_of(&self, param: &GenericParam) -> Vec<TraitNeededByBody<'_>> {
        (param.bounds.iter())
            .map(|bound| TraitNeededByBody {
                name: self.name(bound.binding),
                span: bound.origins.needed_in_impl_body(),
            })
            .collect()
    }

    fn copied(&self, destructor: &TypedTraitImpl, head: BindingId) -> Option<Diagnostic> {
        let copied = self.copy_derive(head).or_else(|| self.copy_impl(head))?;
        let copy_trait = self.copy_traits().first().copied()?;
        let site = self.site(destructor, head);
        Some(DestructorProblems::copied(
            &site,
            self.name(copy_trait),
            copied,
        ))
    }

    fn copy_derive(&self, head: BindingId) -> Option<Span> {
        let types = self.declarations.types();
        let (derives, written) = match types.structs().get(head) {
            Some(structure) => (&structure.derives, structure.written_derive),
            None => {
                let enumeration = types.enums().get(head)?;
                (&enumeration.derives, enumeration.written_derive)
            }
        };
        (derives.contains(&StructDerives::derive_name(CopyTrait::PATH)))
            .then_some(written)
            .flatten()
    }

    fn copy_impl(&self, head: BindingId) -> Option<Span> {
        let copy_traits = self.copy_traits();
        (self.declarations.traits().impls().iter())
            .find(|implementation| {
                copy_traits.contains(&implementation.trait_binding)
                    && matches!(implementation.implementor, Type::Named(copied, _) if copied == head)
            })
            .map(|implementation| implementation.implementor_span)
    }

    fn copy_traits(&self) -> Vec<BindingId> {
        let traits = self.declarations.traits().table();
        traits.with_paths(&[CopyTrait::PATH])
    }

    fn site(&self, destructor: &TypedTraitImpl, head: BindingId) -> DestructorSite<'_> {
        DestructorSite {
            trait_name: self.name(destructor.trait_binding),
            type_name: NameDisplay::new(self.bindings).show(head),
            span: destructor.implementor_span,
        }
    }

    fn name(&self, binding: BindingId) -> &str {
        self.bindings.get(binding).name()
    }

    fn are_distinct_parameters(arguments: &[Type]) -> bool {
        let mut parameters = FxHashSet::default();
        (arguments.iter()).all(|argument| {
            matches!(argument, Type::Generic(parameter) if parameters.insert(*parameter))
        })
    }
}
