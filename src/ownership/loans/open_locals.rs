use super::dropped_value::DroppedValue;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct OpenLocals {
    holders: Vec<DroppedValue>,
}

impl OpenLocals {
    pub fn open(&mut self, holder: DroppedValue) {
        self.holders.push(holder);
    }

    pub fn closed_with<'b>(
        &mut self,
        scope: impl Iterator<Item = &'b TypedBinder> + Clone,
    ) -> Vec<DroppedValue> {
        let opened_here =
            |holder: &mut DroppedValue| (scope.clone()).any(|own| own.binding == holder.binding());
        self.holders.extract_if(.., opened_here).collect()
    }

    pub fn in_the_whole_body(&self) -> Vec<DroppedValue> {
        self.holders.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::OpenLocals;
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::dropped_value::DroppedValue;
    use crate::types::HiddenValues;

    struct LocalsFixture;

    impl LocalsFixture {
        fn holder(local: BindingId) -> DroppedValue {
            DroppedValue::new(local, HiddenValues::Closures)
        }

        fn bindings(holders: &[DroppedValue]) -> Vec<BindingId> {
            holders.iter().map(DroppedValue::binding).collect()
        }
    }

    #[test]
    fn a_holder_is_open_until_its_scope_closes() {
        let source =
            LambdaSource::new("(defn main () (local a 1) (local b 2) (local c 3) (println a b c))");
        let [first, second, third] = ["a", "b", "c"].map(|name| source.binder(name));
        let mut locals = OpenLocals::default();
        for local in [first, second, third] {
            locals.open(LocalsFixture::holder(local.binding));
        }
        assert_eq!(
            LocalsFixture::bindings(&locals.closed_with([first, third].into_iter())),
            [first.binding, third.binding]
        );
        assert_eq!(
            LocalsFixture::bindings(&locals.in_the_whole_body()),
            [second.binding]
        );
    }
}
