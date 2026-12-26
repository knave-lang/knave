use super::call_scope::ScopedValue;
use super::declared_paths::DeclaredPaths;
use super::field_values::FieldValues;
use super::value_part::ValuePart;
use crate::core::BindingId;
use crate::types::{TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr};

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
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => read.bound_value().into_iter().collect(),
            TypedExprKind::Variant(variant, payloads, order) => {
                let payloads: Vec<_> = (order.in_field_order(payloads).into_iter())
                    .map(|payload| ScopedValue::whole(payload, scope))
                    .collect();
                self.parts_read(*variant, &payloads, part)
            }
            TypedExprKind::Struct(structure) => self.of_struct(structure, read),
            _ => Self::operands_of(read),
        }
    }

    fn operands_of(read: &ScopedValue<'p>) -> Vec<ScopedValue<'p>> {
        let ScopedValue { value, part, scope } = read;
        match &value.kind {
            TypedExprKind::Borrow(_, inner) => {
                vec![ScopedValue::whole(inner, scope).with_part(part.clone())]
            }
            TypedExprKind::Try { value: tried, .. } => vec![read.within_a_holder(tried)],
            TypedExprKind::Assoc(base, path, item) => vec![
                ScopedValue::whole(base, scope).with_part(part.clone()),
                ScopedValue::whole(item, scope).with_part(part.below(path.len())),
            ],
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
