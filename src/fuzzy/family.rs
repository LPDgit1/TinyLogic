//! Precisely named fuzzy truth-function families over the unit interval.

use std::error::Error;
use std::fmt;

use crate::ast::TruthConstant;

/// Stable fuzzy-family IDs in presentation order.
pub const FUZZY_FAMILY_IDS: [&str; 4] = [
    "zadeh-kd",
    "lukasiewicz-weak",
    "lukasiewicz-strong",
    "godel",
];

/// A reason an externally supplied fuzzy degree is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FuzzyValueErrorKind {
    /// NaN and positive or negative infinity are not fuzzy degrees.
    NotFinite,
    /// Finite fuzzy degrees must lie in the closed unit interval.
    OutsideUnitInterval,
}

/// A structured invalid fuzzy degree.
///
/// `index` identifies the value in its surrounding input: an assignment slot
/// for scalar evaluation, a flattened position for batches, and an operand
/// position for direct family operations (`0` for unary/left and `1` for
/// right).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuzzyValueError {
    pub index: usize,
    pub value: f64,
    pub kind: FuzzyValueErrorKind,
}

impl fmt::Display for FuzzyValueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            FuzzyValueErrorKind::NotFinite => write!(
                formatter,
                "fuzzy value {} at index {} is not finite",
                self.value, self.index
            ),
            FuzzyValueErrorKind::OutsideUnitInterval => write!(
                formatter,
                "fuzzy value {} at index {} is outside the closed interval [0, 1]",
                self.value, self.index
            ),
        }
    }
}

impl Error for FuzzyValueError {}

/// Validates one externally supplied fuzzy degree without clamping it.
pub fn validate_fuzzy_value(index: usize, value: f64) -> Result<(), FuzzyValueError> {
    if !value.is_finite() {
        Err(FuzzyValueError {
            index,
            value,
            kind: FuzzyValueErrorKind::NotFinite,
        })
    } else if !(0.0..=1.0).contains(&value) {
        Err(FuzzyValueError {
            index,
            value,
            kind: FuzzyValueErrorKind::OutsideUnitInterval,
        })
    } else {
        Ok(())
    }
}

/// Human- and machine-readable equations for one fuzzy family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuzzyFamilyDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub not: &'static str,
    pub and: &'static str,
    pub or: &'static str,
    pub implies: &'static str,
    pub iff: &'static str,
}

/// One complete interpretation of TinyLogic's five primitive connectives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FuzzyFamily {
    /// Min/max operations, standard negation, and Kleene-Dienes implication.
    ZadehKleeneDienes,
    /// Lattice min/max with Łukasiewicz negation and implication.
    LukasiewiczWeak,
    /// Strong Łukasiewicz t-norm/t-conorm with Łukasiewicz implication.
    LukasiewiczStrong,
    /// Gödel min/max, residual implication, and residual crisp negation.
    Godel,
}

impl FuzzyFamily {
    /// Returns all built-ins in [`FUZZY_FAMILY_IDS`] order.
    #[must_use]
    pub const fn all() -> [Self; 4] {
        [
            Self::ZadehKleeneDienes,
            Self::LukasiewiczWeak,
            Self::LukasiewiczStrong,
            Self::Godel,
        ]
    }

    /// Looks up an exact, case-sensitive stable ID.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::all().into_iter().find(|family| family.id() == id)
    }

    /// Returns the stable machine ID.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::ZadehKleeneDienes => "zadeh-kd",
            Self::LukasiewiczWeak => "lukasiewicz-weak",
            Self::LukasiewiczStrong => "lukasiewicz-strong",
            Self::Godel => "godel",
        }
    }

    /// Returns the display name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ZadehKleeneDienes => "Zadeh min/max with Kleene-Dienes implication",
            Self::LukasiewiczWeak => "Łukasiewicz weak (lattice)",
            Self::LukasiewiczStrong => "Łukasiewicz strong",
            Self::Godel => "Gödel (residual negation)",
        }
    }

    /// Returns exact equations suitable for inspection and contextual help.
    #[must_use]
    pub const fn definition(self) -> FuzzyFamilyDefinition {
        let iff = "AND(IMPLIES(a,b), IMPLIES(b,a))";
        match self {
            Self::ZadehKleeneDienes => FuzzyFamilyDefinition {
                id: "zadeh-kd",
                name: "Zadeh min/max with Kleene-Dienes implication",
                not: "1 - a",
                and: "min(a,b)",
                or: "max(a,b)",
                implies: "max(1-a,b)",
                iff,
            },
            Self::LukasiewiczWeak => FuzzyFamilyDefinition {
                id: "lukasiewicz-weak",
                name: "Łukasiewicz weak (lattice)",
                not: "1 - a",
                and: "min(a,b)",
                or: "max(a,b)",
                implies: "min(1,1-a+b)",
                iff,
            },
            Self::LukasiewiczStrong => FuzzyFamilyDefinition {
                id: "lukasiewicz-strong",
                name: "Łukasiewicz strong",
                not: "1 - a",
                and: "max(0,a+b-1)",
                or: "min(1,a+b)",
                implies: "min(1,1-a+b)",
                iff,
            },
            Self::Godel => FuzzyFamilyDefinition {
                id: "godel",
                name: "Gödel (residual negation)",
                not: "if a == 0 then 1 else 0",
                and: "min(a,b)",
                or: "max(a,b)",
                implies: "if a <= b then 1 else b",
                iff,
            },
        }
    }

    /// Maps language-level constants to unit-interval endpoints.
    #[must_use]
    pub const fn constant(self, value: TruthConstant) -> f64 {
        match value {
            TruthConstant::False => 0.0,
            TruthConstant::True => 1.0,
        }
    }

    /// Applies checked fuzzy negation.
    pub fn not(self, value: f64) -> Result<f64, FuzzyValueError> {
        validate_fuzzy_value(0, value)?;
        Ok(self.apply_not(value))
    }

    /// Applies checked fuzzy conjunction.
    pub fn and(self, left: f64, right: f64) -> Result<f64, FuzzyValueError> {
        self.checked_binary(left, right, Self::apply_and)
    }

    /// Applies checked fuzzy disjunction.
    pub fn or(self, left: f64, right: f64) -> Result<f64, FuzzyValueError> {
        self.checked_binary(left, right, Self::apply_or)
    }

    /// Applies checked fuzzy implication.
    pub fn implies(self, left: f64, right: f64) -> Result<f64, FuzzyValueError> {
        self.checked_binary(left, right, Self::apply_implies)
    }

    /// Applies checked fuzzy biconditional.
    ///
    /// Every family defines this explicitly as its own conjunction of both
    /// directed implications.
    pub fn iff(self, left: f64, right: f64) -> Result<f64, FuzzyValueError> {
        self.checked_binary(left, right, Self::apply_iff)
    }

    fn checked_binary(
        self,
        left: f64,
        right: f64,
        operation: fn(Self, f64, f64) -> f64,
    ) -> Result<f64, FuzzyValueError> {
        validate_fuzzy_value(0, left)?;
        validate_fuzzy_value(1, right)?;
        Ok(operation(self, left, right))
    }

    #[inline]
    pub(crate) fn apply_not(self, value: f64) -> f64 {
        match self {
            Self::ZadehKleeneDienes | Self::LukasiewiczWeak | Self::LukasiewiczStrong => {
                1.0 - value
            }
            Self::Godel => {
                if value == 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    #[inline]
    pub(crate) fn apply_and(self, left: f64, right: f64) -> f64 {
        match self {
            Self::ZadehKleeneDienes | Self::LukasiewiczWeak | Self::Godel => left.min(right),
            Self::LukasiewiczStrong => 0.0_f64.max(left + right - 1.0),
        }
    }

    #[inline]
    pub(crate) fn apply_or(self, left: f64, right: f64) -> f64 {
        match self {
            Self::ZadehKleeneDienes | Self::LukasiewiczWeak | Self::Godel => left.max(right),
            Self::LukasiewiczStrong => 1.0_f64.min(left + right),
        }
    }

    #[inline]
    pub(crate) fn apply_implies(self, left: f64, right: f64) -> f64 {
        match self {
            Self::ZadehKleeneDienes => (1.0 - left).max(right),
            Self::LukasiewiczWeak | Self::LukasiewiczStrong => 1.0_f64.min(1.0 - left + right),
            Self::Godel => {
                if left <= right {
                    1.0
                } else {
                    right
                }
            }
        }
    }

    #[inline]
    pub(crate) fn apply_iff(self, left: f64, right: f64) -> f64 {
        let forward = self.apply_implies(left, right);
        let backward = self.apply_implies(right, left);
        self.apply_and(forward, backward)
    }
}

/// Looks up an exact built-in fuzzy family ID.
#[must_use]
pub fn fuzzy_family(id: &str) -> Option<FuzzyFamily> {
    FuzzyFamily::from_id(id)
}

/// Returns the four built-ins in stable order.
#[must_use]
pub const fn fuzzy_families() -> [FuzzyFamily; 4] {
    FuzzyFamily::all()
}
