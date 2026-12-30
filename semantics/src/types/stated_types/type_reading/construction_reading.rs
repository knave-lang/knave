use super::value_reader::ValueReader;
use crate::core::{BindingId, FieldLabel};
use crate::types::fields::{AccessPath, AccessStep};
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedStructExpr};

pub(super) struct ConstructionReading<'t, V> {
    reading: &'t mut V,
}

impl<'t, 'r, V: ValueReader<'r>> ConstructionReading<'t, V> {
    pub(super) fn new(reading: &'t mut V) -> Self {
        Self { reading }
    }

    pub(super) fn structure(&mut self, structure: &TypedStructExpr, ty: &Type) -> Type {
        match structure {
            TypedStructExpr::New(structure, fields) => {
                let owner = self.reading.owner(*structure);
                self.fields(&owner, fields);
                owner
            }
            TypedStructExpr::Update(_, base, fields) => {
                let owner = self.reading.read(base);
                self.fields(&owner, fields);
                owner
            }
            TypedStructExpr::Field(owner, label) => {
                let owner = self.reading.read(owner);
                self.reading
                    .field(&owner, label)
                    .unwrap_or_else(|| ty.clone())
            }
        }
    }

    fn fields(&mut self, owner: &Type, fields: &[(FieldLabel, TypedExpr)]) {
        for (label, value) in fields {
            let value = self.reading.read(value);
            let declared = self.reading.field(owner, label);
            if let Some(declared) = declared {
                self.reading.meet(&declared, &value);
            }
        }
    }

    pub(super) fn variant(&mut self, variant: BindingId, values: &[&TypedExpr]) -> Type {
        let (owner, payloads) = self.reading.variant(variant);
        for (payload, value) in payloads.iter().zip(values) {
            let value = self.reading.read(value);
            self.reading.meet(payload, &value);
        }
        owner
    }

    pub(super) fn changed(
        &mut self,
        owner: &TypedExpr,
        path: &AccessPath<&TypedExpr>,
        value: &TypedExpr,
    ) -> Type {
        let changed = self.reading.read(owner);
        let mut place = changed.clone();
        for step in path.steps() {
            place = self.part(&place, step);
        }
        let written = self.reading.read(value);
        self.reading.meet(&place, &written);
        changed
    }

    fn part(&mut self, owner: &Type, step: &AccessStep<&TypedExpr>) -> Type {
        let part = match step {
            AccessStep::Field(_, label) => self.reading.field(owner, label),
            AccessStep::Index(index) => {
                let read = self.reading.read(index);
                self.reading.meet(&index.ty, &read);
                self.argument(owner, 0)
            }
            AccessStep::MapKey(key) => {
                let read = self.reading.read(key);
                if let Some(declared) = self.argument(owner, 0) {
                    self.reading.meet(&declared, &read);
                }
                self.argument(owner, 1)
            }
        };
        part.unwrap_or_else(|| self.reading.state().open.holes.hole())
    }

    fn argument(&mut self, owner: &Type, position: usize) -> Option<Type> {
        let owner = self.reading.state().open.holes.beneath_pointers(owner);
        owner.parts().get(position).map(|part| (*part).clone())
    }
}
