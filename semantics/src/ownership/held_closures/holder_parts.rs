use std::borrow::Cow;

use rustc_hash::FxHashMap;

use super::held_closure_kinds::HeldClosureKinds;
use super::held_type_arguments::HeldTypeArguments;
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    AccessStep, DeclaredHolders, DeclaredParts, Type, TypedBinder, TypedExpr, TypedMatch,
    TypedPattern, TypedPatternKind,
};

#[derive(Clone, Copy)]
pub(in crate::ownership) struct HolderParts<'a> {
    declared: DeclaredHolders<'a>,
}

impl<'a> HolderParts<'a> {
    pub(in crate::ownership) fn new(declared: DeclaredHolders<'a>) -> Self {
        Self { declared }
    }

    pub(in crate::ownership) fn raise_from_payloads(
        &self,
        holder: &mut Type,
        variant: BindingId,
        payloads: &[Type],
    ) {
        if let Some(declared) = self.declared.payloads(variant) {
            Self::raise_from_parts(holder, &declared, payloads);
        }
    }

    pub(in crate::ownership) fn raise_from_field(
        &self,
        holder: &mut Type,
        label: &FieldLabel,
        value: &Type,
    ) {
        if let Some(declared) = self.field(holder, label) {
            Self::raise_from_parts(holder, &declared, std::slice::from_ref(value));
        }
    }

    pub(in crate::ownership) fn raise_along(
        &self,
        holder: &mut Type,
        steps: &[AccessStep<TypedExpr>],
        item: &Type,
    ) {
        match (steps.split_first(), holder) {
            (Some((AccessStep::Field(_, label), later)), holder) => {
                if let Some(mut field) = self.field_type(holder, label) {
                    self.raise_along(&mut field, later, item);
                    self.raise_from_field(holder, label, &field);
                }
            }
            (Some((_, later)), Type::Named(_, parts)) => {
                if let Some(held) = parts.last_mut() {
                    self.raise_along(held, later, item);
                }
            }
            (_, holder) => HeldClosureKinds::of(item).raise_in(holder),
        }
    }

    fn raise_from_parts(holder: &mut Type, declared: &DeclaredParts<'_>, used: &[Type]) {
        let mut arguments = HeldTypeArguments::default();
        for (declared, used) in declared.types().iter().zip(used) {
            arguments.bind(declared, used);
        }
        arguments.raise_in(holder, &declared.holder());
    }

    pub(in crate::ownership) fn field_type(
        &self,
        holder: &Type,
        label: &FieldLabel,
    ) -> Option<Type> {
        let declared = self.field(holder, label)?;
        Self::held_parts(&declared, holder).pop()
    }

    pub(in crate::ownership) fn types_bound_in<'p>(
        &self,
        matched: &'p TypedMatch,
        holder: Option<&Type>,
    ) -> impl Iterator<Item = Cow<'p, Type>> {
        let mut holding = holder.map_or_else(FxHashMap::default, |holder| {
            self.function_holding_parts(matched, holder)
        });
        (matched.arms.iter())
            .flat_map(|arm| arm.pattern.binders())
            .map(move |binder| match holding.remove(&binder.binding) {
                Some(held) => Cow::Owned(held),
                None => Cow::Borrowed(&binder.ty),
            })
    }

    fn function_holding_parts(
        &self,
        matched: &TypedMatch,
        holder: &Type,
    ) -> FxHashMap<BindingId, Type> {
        (matched.arms.iter())
            .flat_map(|arm| self.bound_by(&arm.pattern, holder))
            .map(|(binder, part)| (binder.binding, part))
            .collect()
    }

    pub(in crate::ownership) fn bound_by<'p>(
        &self,
        pattern: &'p TypedPattern,
        holder: &Type,
    ) -> Vec<(&'p TypedBinder, Type)> {
        if !holder.holds_function() {
            return Vec::new();
        }
        let (declared, patterns) = match &pattern.kind {
            TypedPatternKind::Bind(binder) => return vec![(binder, holder.clone())],
            TypedPatternKind::Variant(variant, parts) => (self.declared.payloads(*variant), parts),
            TypedPatternKind::Struct(structure, parts) => (self.declared.fields(*structure), parts),
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => return Vec::new(),
        };
        let held = declared.map_or_else(Vec::new, |declared| Self::held_parts(&declared, holder));
        (patterns.iter().zip(&held))
            .flat_map(|(pattern, part)| self.bound_by(pattern, part))
            .collect()
    }

    fn held_parts(declared: &DeclaredParts<'_>, holder: &Type) -> Vec<Type> {
        let Type::Named(_, arguments) = holder.referent() else {
            return Vec::new();
        };
        let replacements = declared.arguments(arguments);
        (declared.types().iter())
            .map(|part| HeldClosureKinds::all_fn(part).substitute(&replacements))
            .collect()
    }

    fn field(&self, holder: &Type, label: &FieldLabel) -> Option<DeclaredParts<'a>> {
        match holder.referent() {
            Type::Named(owner, _) => self.declared.field(*owner, label),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HolderParts;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::{ClosureKind, DeclaredHolders, Type, TypedExprKind};

    struct PathFixture {
        source: TypedProgramFixture,
    }

    impl PathFixture {
        fn with_path(path: &str) -> Self {
            let source = format!(
                "(defstruct (trip action)
                   :name str
                   :drives (vec action)
                   :spares (sorted-map str action))
                 (defn main ()
                   (local drive (fn () 1))
                   (local trips
                     (vec (->trip \"north\" (vec drive) (sorted-map \"a\" drive))))
                   (local changed (assoc-in trips {path} drive))
                   (println (len changed)))"
            );
            Self {
                source: TypedProgramFixture::new(&source),
            }
        }

        fn raised_from(&self, item: ClosureKind) -> Type {
            let changed = self.source.last_let_value("main");
            let TypedExprKind::Assoc(_, path, _) = &changed.kind else {
                panic!("the last local holds the update");
            };
            let program = self.source.program();
            let declared = DeclaredHolders::new(program.declarations.types(), &program.bindings);
            let mut holder = changed.ty.clone();
            let item = Type::Function(item, Vec::new(), Box::new(Type::unit()));
            HolderParts::new(declared).raise_along(&mut holder, path.steps(), &item);
            holder
        }

        fn kind_in(trips: &Type) -> Option<ClosureKind> {
            match trips {
                Type::Function(kind, _, _) => Some(*kind),
                Type::Named(_, parts) => parts.last().and_then(Self::kind_in),
                _ => None,
            }
        }
    }

    #[test]
    fn an_item_put_in_a_field_after_an_index_raises_the_closure_of_the_element() {
        for path in ["(0 :drives 0)", "(0 :spares \"b\")"] {
            let raised = PathFixture::with_path(path).raised_from(ClosureKind::FnMut);
            assert_eq!(PathFixture::kind_in(&raised), Some(ClosureKind::FnMut));
        }
    }

    #[test]
    fn an_item_that_changes_nothing_raises_nothing() {
        let raised = PathFixture::with_path("(0 :drives 0)").raised_from(ClosureKind::Fn);
        assert_eq!(PathFixture::kind_in(&raised), Some(ClosureKind::Fn));
    }
}
