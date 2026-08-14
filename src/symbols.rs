//! Deterministic variable interning.

use std::collections::HashMap;

/// A compact identifier assigned to a variable name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SymbolId(pub u32);

impl SymbolId {
    /// Return this symbol's zero-based index in a dense assignment array.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// Interns variable names in deterministic first-appearance order.
///
/// IDs are dense: the first distinct name gets `SymbolId(0)`, the second gets
/// `SymbolId(1)`, and so on. Re-interning a name returns its existing ID.
#[derive(Clone, Debug, Default)]
pub struct SymbolTable {
    names: Vec<String>,
    by_name: HashMap<String, SymbolId>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the ID for `name`, creating one if this is its first appearance.
    pub fn intern(&mut self, name: &str) -> SymbolId {
        if let Some(id) = self.lookup(name) {
            return id;
        }

        let raw_id = u32::try_from(self.names.len())
            .expect("a TinyLogic symbol table cannot contain more than u32::MAX names");
        let id = SymbolId(raw_id);
        let owned = name.to_owned();
        self.names.push(owned.clone());
        self.by_name.insert(owned, id);
        id
    }

    /// Look up an already-interned name without modifying the table.
    pub fn lookup(&self, name: &str) -> Option<SymbolId> {
        self.by_name.get(name).copied()
    }

    /// Look up the original name for an ID.
    pub fn name(&self, id: SymbolId) -> Option<&str> {
        self.names.get(id.index()).map(String::as_str)
    }

    /// Alias for [`SymbolTable::name`], useful when turning IDs back into text.
    pub fn resolve(&self, id: SymbolId) -> Option<&str> {
        self.name(id)
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Iterate over `(ID, name)` pairs in first-appearance (and ID) order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (SymbolId, &str)> + '_ {
        self.names.iter().enumerate().map(|(index, name)| {
            let id = SymbolId(index as u32);
            (id, name.as_str())
        })
    }

    /// Iterate over names in first-appearance (and ID) order.
    pub fn names(&self) -> impl ExactSizeIterator<Item = &str> + '_ {
        self.names.iter().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::{SymbolId, SymbolTable};

    #[test]
    fn interning_is_dense_stable_and_ordered() {
        let mut symbols = SymbolTable::new();

        assert_eq!(symbols.intern("q"), SymbolId(0));
        assert_eq!(symbols.intern("p"), SymbolId(1));
        assert_eq!(symbols.intern("q"), SymbolId(0));
        assert_eq!(symbols.len(), 2);
        assert_eq!(symbols.lookup("missing"), None);
        assert_eq!(symbols.name(SymbolId(1)), Some("p"));

        let ordered: Vec<_> = symbols.iter().collect();
        assert_eq!(ordered, vec![(SymbolId(0), "q"), (SymbolId(1), "p")]);
    }
}
