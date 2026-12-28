//! A change Hana offers. Nothing happens until it is confirmed; it expires, it is refused when
//! the data moved on in the meantime, and it can be undone exactly.

use serde::Serialize;
use serde_json::{Map, Value};

/// A proposal is good for ten minutes.
pub const LIFETIME_MS: i64 = 10 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change<A> {
    pub at: A,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewRecord {
    pub block: String,
    pub period: String,
    pub person: String,
    pub values: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Plan<A> {
    Cells(Vec<Change<A>>),
    Record(NewRecord),
}

/// What the host lets a proposal touch. Its writes pass the same checks as writing by hand.
pub trait Book {
    type Address: Clone;
    type Error;
    fn read(&self, at: &Self::Address) -> Result<Option<Value>, Self::Error>;
    fn write(&mut self, at: &Self::Address, value: Option<&Value>) -> Result<(), Self::Error>;
    /// Adds a row and returns its id.
    fn add(&mut self, record: &NewRecord) -> Result<String, Self::Error>;
    /// The values of a row, `None` once it is gone.
    fn row(&self, id: &str) -> Result<Option<Map<String, Value>>, Self::Error>;
    fn delete(&mut self, id: &str) -> Result<(), Self::Error>;
}

/// What was done, kept so it can be taken back.
#[derive(Debug, Clone, PartialEq)]
pub enum Done<A> {
    Cells(Vec<Change<A>>),
    Row {
        id: String,
        values: Map<String, Value>,
    },
}

#[derive(Debug, PartialEq)]
pub enum Failure<E> {
    Expired,
    /// The data changed after the proposal was made.
    Changed,
    Host(E),
}

/// Applies the whole plan or none of it.
pub fn apply<B: Book>(
    book: &mut B,
    plan: &Plan<B::Address>,
    made_ms: i64,
    now_ms: i64,
) -> Result<Done<B::Address>, Failure<B::Error>> {
    if now_ms - made_ms > LIFETIME_MS {
        return Err(Failure::Expired);
    }
    match plan {
        Plan::Cells(changes) => {
            for change in changes {
                if book.read(&change.at).map_err(Failure::Host)? != change.before {
                    return Err(Failure::Changed);
                }
            }
            for (written, change) in changes.iter().enumerate() {
                if let Err(error) = book.write(&change.at, change.after.as_ref()) {
                    for undo in changes.iter().take(written).rev() {
                        book.write(&undo.at, undo.before.as_ref())
                            .map_err(Failure::Host)?;
                    }
                    return Err(Failure::Host(error));
                }
            }
            Ok(Done::Cells(changes.clone()))
        }
        Plan::Record(record) => {
            let id = book.add(record).map_err(Failure::Host)?;
            let values = book.row(&id).map_err(Failure::Host)?.unwrap_or_default();
            Ok(Done::Row { id, values })
        }
    }
}

/// Takes back what is still as Hana left it. Returns how many things were left alone because
/// the person changed them since.
pub fn undo<B: Book>(book: &mut B, done: &Done<B::Address>) -> Result<usize, B::Error> {
    let mut kept = 0;
    match done {
        Done::Cells(changes) => {
            for change in changes.iter().rev() {
                if book.read(&change.at)? == change.after {
                    book.write(&change.at, change.before.as_ref())?;
                } else {
                    kept += 1;
                }
            }
        }
        Done::Row { id, values } => match book.row(id)? {
            Some(now) if now == *values => book.delete(id)?,
            _ => kept += 1,
        },
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Fake {
        cells: BTreeMap<u8, Value>,
        rows: BTreeMap<String, Map<String, Value>>,
        refuse: Option<u8>,
    }

    impl Book for Fake {
        type Address = u8;
        type Error = &'static str;
        fn read(&self, at: &u8) -> Result<Option<Value>, &'static str> {
            Ok(self.cells.get(at).cloned())
        }
        fn write(&mut self, at: &u8, value: Option<&Value>) -> Result<(), &'static str> {
            if self.refuse == Some(*at) {
                return Err("no");
            }
            match value {
                Some(v) => self.cells.insert(*at, v.clone()),
                None => self.cells.remove(at),
            };
            Ok(())
        }
        fn add(&mut self, record: &NewRecord) -> Result<String, &'static str> {
            self.rows.insert("r".into(), record.values.clone());
            Ok("r".into())
        }
        fn row(&self, id: &str) -> Result<Option<Map<String, Value>>, &'static str> {
            Ok(self.rows.get(id).cloned())
        }
        fn delete(&mut self, id: &str) -> Result<(), &'static str> {
            self.rows.remove(id);
            Ok(())
        }
    }

    fn plan() -> Plan<u8> {
        Plan::Cells(vec![
            Change {
                at: 1,
                before: Some(json!("half")),
                after: Some(json!("done")),
            },
            Change {
                at: 2,
                before: None,
                after: Some(json!("done")),
            },
        ])
    }

    fn start() -> Fake {
        let mut book = Fake::default();
        book.cells.insert(1, json!("half"));
        book
    }

    #[test]
    fn undo_restores_the_exact_values_but_not_over_a_later_edit() {
        let mut book = start();
        let done = apply(&mut book, &plan(), 0, 1).unwrap();
        assert_eq!(undo(&mut book, &done), Ok(0));
        assert_eq!(book.cells, start().cells);

        let done = apply(&mut book, &plan(), 0, 1).unwrap();
        book.cells.insert(2, json!("by hand"));
        assert_eq!(undo(&mut book, &done), Ok(1));
        assert_eq!(book.cells.get(&2), Some(&json!("by hand")));
        assert_eq!(book.cells.get(&1), Some(&json!("half")));
    }

    #[test]
    fn an_old_or_outdated_proposal_writes_nothing() {
        let mut book = start();
        assert_eq!(
            apply(&mut book, &plan(), 0, LIFETIME_MS + 1),
            Err(Failure::Expired)
        );
        book.cells.insert(2, json!("done"));
        assert_eq!(apply(&mut book, &plan(), 0, 1), Err(Failure::Changed));
        assert_eq!(book.cells.get(&1), Some(&json!("half")));
    }

    #[test]
    fn a_refused_write_leaves_nothing_half_done() {
        let mut book = start();
        book.refuse = Some(2);
        assert_eq!(apply(&mut book, &plan(), 0, 1), Err(Failure::Host("no")));
        assert_eq!(book.cells, start().cells);
    }
}
