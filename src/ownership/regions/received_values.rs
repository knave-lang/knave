use rustc_hash::{FxHashMap, FxHashSet};

use super::in_place_call::InPlaceCall;
use super::place_path::PlacePath;
use crate::core::{BindingId, BindingKind, VariantInfo};
use crate::ownership::place_origins::PlaceOrigins;
use crate::types::{
    PassedCall, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedMatch, TypedPattern, TypedPatternKind, TypedProgram,
};

pub(super) struct ReceivedValue<'e> {
    pub value: &'e TypedExpr,
    pub part: PlacePath,
}

pub(super) struct ReceivedValues<'p, 'e> {
    program: &'p TypedProgram,
    parameters: FxHashSet<BindingId>,
    by_local: FxHashMap<BindingId, Vec<ReceivedValue<'e>>>,
    changed: FxHashSet<BindingId>,
}

impl<'p, 'e> ReceivedValues<'p, 'e> {
    pub(super) fn in_body_of(program: &'p TypedProgram, lambda: &'e TypedLambda) -> Self {
        let mut received = Self {
            program,
            parameters: lambda.params.iter().map(|param| param.binding).collect(),
            by_local: FxHashMap::default(),
            changed: FxHashSet::default(),
        };
        received.block(&lambda.body);
        received
    }

    pub(super) fn of(&self, local: BindingId) -> Option<&[ReceivedValue<'e>]> {
        self.by_local.get(&local).map(Vec::as_slice)
    }

    pub(super) fn of_unchanged(&self, local: BindingId) -> Option<&[ReceivedValue<'e>]> {
        self.of(local).filter(|_| !self.changed.contains(&local))
    }

    fn block(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                self.receive(binder.binding, value, PlacePath::default());
            }
            self.expr(item.expr());
        }
    }

    fn receive(&mut self, local: BindingId, value: &'e TypedExpr, part: PlacePath) {
        if !self.parameters.contains(&local) {
            let received = self.by_local.entry(local).or_default();
            received.push(ReceivedValue { value, part });
        }
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        match Self::replaced_local(expr) {
            Some((local, value)) => self.receive(local, value, PlacePath::default()),
            None => self.changed.extend(PlaceOrigins::changed_by(expr)),
        }
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => return self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => return self.matched(matched),
            TypedExprKind::Fn(lambda) => return self.block(&lambda.body),
            _ => self.called_in_place(expr),
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn replaced_local(expr: &'e TypedExpr) -> Option<(BindingId, &'e TypedExpr)> {
        let TypedExprKind::Assign(assignment) = &expr.kind else {
            return None;
        };
        match &assignment.place().value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local))
                if assignment.path.is_the_whole_place() =>
            {
                Some((*local, &assignment.value().value))
            }
            _ => None,
        }
    }

    fn called_in_place(&mut self, expr: &'e TypedExpr) {
        let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) else {
            return;
        };
        if let TypedExprKind::Fn(lambda) = &callee.kind {
            let call = InPlaceCall::new(lambda, arguments);
            for (parameter, value) in [call.first_values(), call.next_values()].concat() {
                self.receive(parameter, value, PlacePath::default());
            }
        }
    }

    fn matched(&mut self, matched: &'e TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            for (binder, part) in self.bound_by(&arm.pattern) {
                self.receive(binder.binding, &matched.value, part);
            }
            self.block(&arm.body);
        }
    }

    fn bound_by(&self, pattern: &'e TypedPattern) -> Vec<(&'e TypedBinder, PlacePath)> {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => vec![(binder, PlacePath::default())],
            TypedPatternKind::Variant(variant, parts) => {
                let held = (0..parts.len()).map(|position| self.payload_of(*variant, position));
                self.bound_by_parts(held, parts)
            }
            TypedPatternKind::Struct(structure, parts) => {
                self.bound_by_parts(self.fields_of(*structure), parts)
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
        }
    }

    fn bound_by_parts(
        &self,
        held: impl IntoIterator<Item = PlacePath>,
        parts: &'e [TypedPattern],
    ) -> Vec<(&'e TypedBinder, PlacePath)> {
        (held.into_iter().zip(parts))
            .flat_map(|(outer, part)| {
                let inner = self.bound_by(part).into_iter();
                inner.map(move |(binder, inner)| (binder, outer.join(&inner)))
            })
            .collect()
    }

    pub(super) fn payload_of(&self, variant: BindingId, position: usize) -> PlacePath {
        let BindingKind::Variant(_, VariantInfo { index, .. }) =
            self.program.bindings.get(variant).kind()
        else {
            unreachable!("a typed variant names a variant binding");
        };
        PlacePath::of_payload(index, position)
    }

    fn fields_of(&self, structure: BindingId) -> Vec<PlacePath> {
        let structs = self.program.declarations.types().structs();
        (structs.get(structure).into_iter())
            .flat_map(|definition| &definition.fields)
            .map(|(name, _)| PlacePath::of_field(name))
            .collect()
    }
}
