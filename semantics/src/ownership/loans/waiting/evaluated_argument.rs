use crate::ownership::loans::passed_holdings::PassedHoldings;
use crate::ownership::loans::place_holdings::PlaceHoldings;
use crate::ownership::loans::point_id::PointId;

pub struct EvaluatedArgument {
    pub evaluated_at: PointId,
    pub value: ArgumentValue,
}

pub enum ArgumentValue {
    Passed(PassedHoldings),
    Waiting(PlaceHoldings),
}
