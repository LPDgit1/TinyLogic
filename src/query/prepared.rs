//! Safe preparation of formula pairs that share one variable namespace.

use std::error::Error;
use std::fmt;

use crate::compiler::{compile, CompileError};
use crate::ir::CompiledFormula;
use crate::parser::{parse, ParseError};
use crate::symbols::SymbolTable;

/// Identifies one input of an equivalence preparation request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormulaSide {
    /// The first/left formula.
    Left,
    /// The second/right formula.
    Right,
}

impl fmt::Display for FormulaSide {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Left => "left",
            Self::Right => "right",
        })
    }
}

/// An ordered, shared mapping from variable names to dense assignment slots.
///
/// Names are retained at the query-preparation boundary rather than in the
/// evaluator hot path. Their order is deterministic: first appearance in the
/// left formula, followed by previously unseen names from the right formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableLayout {
    names: Vec<String>,
}

impl VariableLayout {
    fn from_symbols(symbols: &SymbolTable) -> Self {
        Self {
            names: symbols.names().map(str::to_owned).collect(),
        }
    }

    /// Returns the number of dense assignment slots.
    #[must_use]
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Returns whether this is the empty layout used by constant-only pairs.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Returns all names in dense assignment-slot order.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Iterates over names in dense assignment-slot order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &str> + '_ {
        self.names.iter().map(String::as_str)
    }
}

/// Two compiled formulas guaranteed to use one shared variable layout.
///
/// Construct this with [`prepare_equivalence`]. The raw compiled programs are
/// exposed for inspection and backend execution, but public equivalence query
/// entry points accept this prepared pair rather than unrelated programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedEquivalence {
    left: CompiledFormula,
    right: CompiledFormula,
    variable_layout: VariableLayout,
}

impl PreparedEquivalence {
    /// Returns the compiled left formula.
    #[must_use]
    pub const fn left_program(&self) -> &CompiledFormula {
        &self.left
    }

    /// Returns the compiled right formula.
    #[must_use]
    pub const fn right_program(&self) -> &CompiledFormula {
        &self.right
    }

    /// Returns the shared name-to-slot layout used to compile both formulas.
    #[must_use]
    pub const fn variable_layout(&self) -> &VariableLayout {
        &self.variable_layout
    }

    /// Returns the shared assignment width.
    #[must_use]
    pub fn variable_count(&self) -> usize {
        self.variable_layout.len()
    }
}

/// A structured failure while preparing a safe equivalence query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EquivalencePreparationError {
    /// One source formula could not be parsed.
    Parse {
        side: FormulaSide,
        error: ParseError,
    },
    /// One parsed formula could not be compiled.
    Compile {
        side: FormulaSide,
        error: CompileError,
    },
}

impl fmt::Display for EquivalencePreparationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { side, error } => {
                write!(formatter, "could not parse {side} formula: {error}")
            }
            Self::Compile { side, error } => {
                write!(formatter, "could not compile {side} formula: {error}")
            }
        }
    }
}

impl Error for EquivalencePreparationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Parse { error, .. } => Some(error),
            Self::Compile { error, .. } => Some(error),
        }
    }
}

/// Parses and compiles two formulas against one shared variable namespace.
///
/// This is the safe public preparation route for equivalence. Independently
/// compiled programs with unrelated slot-zero variables cannot be passed to a
/// normal public equivalence query by accident.
pub fn prepare_equivalence(
    left_source: &str,
    right_source: &str,
) -> Result<PreparedEquivalence, EquivalencePreparationError> {
    let mut symbols = SymbolTable::new();
    let left_expression =
        parse(left_source, &mut symbols).map_err(|error| EquivalencePreparationError::Parse {
            side: FormulaSide::Left,
            error,
        })?;
    let right_expression =
        parse(right_source, &mut symbols).map_err(|error| EquivalencePreparationError::Parse {
            side: FormulaSide::Right,
            error,
        })?;
    let variable_layout = VariableLayout::from_symbols(&symbols);
    let variable_count = variable_layout.len();
    let left = compile(&left_expression, variable_count).map_err(|error| {
        EquivalencePreparationError::Compile {
            side: FormulaSide::Left,
            error,
        }
    })?;
    let right = compile(&right_expression, variable_count).map_err(|error| {
        EquivalencePreparationError::Compile {
            side: FormulaSide::Right,
            error,
        }
    })?;

    Ok(PreparedEquivalence {
        left,
        right,
        variable_layout,
    })
}
