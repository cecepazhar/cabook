//! One cell address for every grid cell (format document, section 6). Rendering, saving,
//! `view_of`, Hana and printing all go through this function.

use crate::period::PeriodKey;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub block: String,
    pub period: PeriodKey,
    pub person: String,
    pub item: String,
    pub field: String,
}

/// One position on a grid axis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AxisValue {
    Item(String),
    Person(String),
    Day(PeriodKey),
    Field(String),
    Single,
}

/// Everything that does not come from the two axes.
#[derive(Debug, Clone)]
pub struct Context<'a> {
    /// Reference (`page.block`) of the block that stores the data.
    pub block: &'a str,
    pub period: PeriodKey,
    /// Selected person for `per_person` blocks, else empty.
    pub person: &'a str,
    /// Item fixed by a `view_of` block, else empty.
    pub item: &'a str,
    /// Field used when no axis names one (`cell.key`).
    pub field: &'a str,
}

pub fn address(context: &Context, row: &AxisValue, col: &AxisValue) -> Address {
    let mut at = Address {
        block: context.block.to_string(),
        period: context.period,
        person: context.person.to_string(),
        item: context.item.to_string(),
        field: context.field.to_string(),
    };
    for value in [row, col] {
        match value {
            AxisValue::Item(k) => at.item.clone_from(k),
            AxisValue::Person(k) => at.person.clone_from(k),
            AxisValue::Day(d) => at.period = *d,
            AxisValue::Field(f) => at.field.clone_from(f),
            AxisValue::Single => {}
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_axis_sets_its_own_part_in_either_order() {
        let context = Context {
            block: "harian.wajib",
            period: PeriodKey::HijriDay(1448, 9, 1),
            person: "",
            item: "puasa",
            field: "v",
        };
        let day = PeriodKey::HijriDay(1448, 9, 12);
        let a = address(
            &context,
            &AxisValue::Person("p1".into()),
            &AxisValue::Day(day),
        );
        let b = address(
            &context,
            &AxisValue::Day(day),
            &AxisValue::Person("p1".into()),
        );
        assert_eq!(a, b);
        assert_eq!(
            (
                a.period,
                a.person.as_str(),
                a.item.as_str(),
                a.field.as_str()
            ),
            (day, "p1", "puasa", "v")
        );
        let c = address(
            &context,
            &AxisValue::Item("tarawih".into()),
            &AxisValue::Field("x".into()),
        );
        assert_eq!((c.item.as_str(), c.field.as_str()), ("tarawih", "x"));
        assert_eq!(c.period, context.period);
    }
}
