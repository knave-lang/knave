use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;
use super::outer_reference::OuterReference;

pub struct RemovedReferences {
    references: usize,
}

impl RemovedReferences {
    pub fn of(references: usize) -> Self {
        Self { references }
    }
}

impl LayerChange for RemovedReferences {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        if layer.collapsed(self.references).is_dropped_in_part {
            vec![layer & OuterReference::CopiedAway]
        } else {
            vec![layer]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RemovedReferences;
    use crate::ownership::loans::layer_change::LayerChange;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::ownership::loans::outer_reference::OuterReference;
    use crate::types::TypedSource;

    #[test]
    fn only_the_loan_of_a_removed_reference_is_marked() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let shapes = LoanShapes::new(&program);
        let within = LoanLayer::from(LoanDepth::at(1));
        let left = |references, layer| RemovedReferences::of(references).change(layer, &shapes);
        let copied_away = OuterReference::CopiedAway;
        assert_eq!(left(0, LoanLayer::TOP), [LoanLayer::TOP]);
        assert_eq!(left(1, LoanLayer::TOP), [LoanLayer::TOP & copied_away]);
        assert_eq!(left(1, within), [within]);
        assert_eq!(left(2, within), [within & copied_away]);
    }
}
