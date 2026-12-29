use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use super::point_id::PointId;

pub struct EvaluatedArgument {
    pub evaluated_at: PointId,
    pub value: ArgumentValue,
}

pub enum ArgumentValue {
    Passed(PassedHoldings),
    Waiting(PlaceHoldings),
}
