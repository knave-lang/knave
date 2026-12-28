use super::call_scope::ScopedValue;
use super::declared_paths::DeclaredPaths;
use super::field_values::FieldValues;
use super::value_part::ValuePart;
use crate::core::BindingId;
use crate::types::{
    AccessPath, AccessStep, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr,
};

pub(super) struct ValueSources<'p> {
    fields: FieldValues<'p>,
    types: DeclaredPaths<'p>,
}

impl<'p> ValueSources<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            fields: FieldValues::new(program),
            types: DeclaredPaths::new(program),
        }
    }

    pub(super) fn of(&self, read: &ScopedValue<'p>) -> Vec<ScopedValue<'p>> {
        let ScopedValue { value, part, scope } = read;
        match &value.kind {
            TypedExprKind::Variant(variant, payloads, order) => {
                let payloads: Vec<_> = (order.in_field_order(payloads).into_iter())
                    .map(|payload| ScopedValue::whole(payload, scope))
                    .collect();
                self.parts_read(*variant, &payloads, part)
            }
            TypedExprKind::Struct(structure) => self.of_struct(structure, read),
            TypedExprKind::Assoc(base, path, item) => {
                let item = ScopedValue::whole(item, scope);
                std::iter::once(ScopedValue::whole(base, scope).with_part(part.clone()))
                    .chain(
                        self.parts_at(path, part)
                            .iter()
                            .map(|at| item.with_part(at.clone())),
                    )
                    .collect()
            }
            _ => Self::operands_of(read),
        }
    }

    fn parts_at(&self, path: &AccessPath<TypedExpr>, read: &ValuePart) -> Vec<ValuePart> {
        (path.steps().iter()).fold(vec![read.clone()], |parts, step| {
            (parts.iter())
                .flat_map(|part| self.parts_after(step, part))
                .collect()
        })
    }

    fn parts_after(&self, step: &AccessStep<TypedExpr>, read: &ValuePart) -> Vec<ValuePart> {
        let AccessStep::Field(owner, label) = step else {
            return vec![read.below(1)];
        };
        let written = self.fields.position(*owner, label);
        (self.types.read_in(*owner, read).into_iter())
            .filter(|(position, _)| Some(*position) == written)
            .map(|(_, part)| part)
            .collect()
    }

    fn operands_of(read: &ScopedValue<'p>) -> Vec<ScopedValue<'p>> {
        let ScopedValue { value, part, scope } = read;
        match &value.kind {
            TypedExprKind::Borrow(_, inner) => {
                vec![ScopedValue::whole(inner, scope).with_part(part.clone())]
            }
            TypedExprKind::Try { value: tried, .. } => vec![read.within_a_holder(tried)],
            _ => Vec::new(),
        }
    }

    fn of_struct(
        &self,
        structure: &'p TypedStructExpr,
        read: &ScopedValue<'p>,
    ) -> Vec<ScopedValue<'p>> {
        let ScopedValue { part, scope, .. } = read;
        match structure {
            TypedStructExpr::New(structure, written) => {
                let fields = self.fields.built(*structure, written, scope);
                self.parts_read(*structure, &fields, part)
            }
            TypedStructExpr::Update(structure, base, written) => {
                let base = ScopedValue::whole(base, scope);
                let fields = self.fields.updated(&base, *structure, written);
                self.parts_read(*structure, &fields, part)
            }
            TypedStructExpr::Field(owner, label) => {
                (self.fields.part_read(&owner.ty, label).into_iter())
                    .map(|field| ScopedValue::whole(owner, scope).with_part(field.of_part(part)))
                    .collect()
            }
        }
    }

    fn parts_read(
        &self,
        holder: BindingId,
        parts: &[ScopedValue<'p>],
        read: &ValuePart,
    ) -> Vec<ScopedValue<'p>> {
        (self.types.read_in(holder, read).into_iter())
            .filter_map(|(position, inner)| {
                let part = parts.get(position)?;
                Some(part.with_part(part.part.of_part(&inner)))
            })
            .collect()
    }
}
