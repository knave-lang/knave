use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;
use super::outer_reference::OuterReference;

pub struct CopiedOutOf {
    pub references: usize,
}

impl CopiedOutOf {
    pub fn possibly(references: Option<usize>) -> Option<Self> {
        match references {
            Some(0) => None,
            _ => Some(Self {
                references: references.unwrap_or_default(),
            }),
        }
    }
}

impl LayerChange for CopiedOutOf {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let collapsed = layer.collapsed(self.references);
        let outer = collapsed.is_dropped_in_part.then_some(LoanLayer::TOP);
        (collapsed.left.into_iter().chain(outer))
            .map(|layer| layer & OuterReference::CopiedAway)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::CopiedOutOf;
    use crate::ownership::loans::layer_change::LayerChange;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::ownership::loans::outer_reference::OuterReference;
    use crate::types::TypedSource;

    struct CopyFixture;

    impl CopyFixture {
        fn copied(references: usize, depth: usize) -> Vec<LoanLayer> {
            let program = TypedSource::expand("(defn main () (println 1))").typed();
            let layer = LoanLayer::from(LoanDepth::at(depth));
            CopiedOutOf { references }.change(layer, &LoanShapes::new(&program))
        }
    }

    #[test]
    fn an_unknown_number_of_references_may_be_copied_out_of() {
        let possible = |references| CopiedOutOf::possibly(references).map(|it| it.references);
        assert_eq!(possible(None), Some(0));
        assert_eq!(possible(Some(0)), None);
        assert_eq!(possible(Some(2)), Some(2));
    }

    #[test]
    fn a_copy_keeps_the_loan_of_each_outer_reference_and_raises_the_others() {
        let top = LoanLayer::TOP & OuterReference::CopiedAway;
        let second = LoanLayer::from(LoanDepth::at(1)) & OuterReference::CopiedAway;
        assert_eq!(CopyFixture::copied(1, 0), [top]);
        assert_eq!(CopyFixture::copied(1, 1), [top]);
        assert_eq!(CopyFixture::copied(1, 2), [second]);
        assert_eq!(CopyFixture::copied(2, 1), [top]);
        assert_eq!(CopyFixture::copied(0, 0), [top]);
    }
}
