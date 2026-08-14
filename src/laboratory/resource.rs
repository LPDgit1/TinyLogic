//! Shared deterministic work accounting for bounded Laboratory operations.
//!
//! A per-candidate limit is not sufficient for combinatorial work: a large
//! number of individually small semantic queries can still be an unsafe
//! request.  This module gives Laboratory algorithms one vocabulary for the
//! resources they plan and consume.

use std::fmt;

/// Independently bounded kinds of combinatorial work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkResource {
    Candidates,
    SemanticValuationRows,
    PartialSearchNodes,
    CompleteCandidates,
}

impl fmt::Display for WorkResource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Candidates => "candidates",
            Self::SemanticValuationRows => "semantic valuation rows",
            Self::PartialSearchNodes => "partial search nodes",
            Self::CompleteCandidates => "complete candidates",
        };
        formatter.write_str(label)
    }
}

/// Structured evidence that the next deterministic unit of work did not fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkBudgetExhaustion {
    pub resource: WorkResource,
    pub consumed: usize,
    pub requested: usize,
    pub limit: usize,
}

impl fmt::Display for WorkBudgetExhaustion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} budget exhausted: {} already consumed, next unit requires {}, limit is {}",
            self.resource, self.consumed, self.requested, self.limit
        )
    }
}

/// Checked counter for one resource kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkAccount {
    resource: WorkResource,
    consumed: usize,
    limit: usize,
}

impl WorkAccount {
    #[must_use]
    pub const fn new(resource: WorkResource, limit: usize) -> Self {
        Self {
            resource,
            consumed: 0,
            limit,
        }
    }

    #[must_use]
    pub const fn resource(self) -> WorkResource {
        self.resource
    }

    #[must_use]
    pub const fn consumed(self) -> usize {
        self.consumed
    }

    #[must_use]
    pub const fn limit(self) -> usize {
        self.limit
    }

    #[must_use]
    pub const fn remaining(self) -> usize {
        self.limit - self.consumed
    }

    /// Charges one indivisible unit. On failure the account is unchanged.
    pub fn try_charge(&mut self, requested: usize) -> Result<(), WorkBudgetExhaustion> {
        let next = self.consumed.checked_add(requested);
        if next.map_or(true, |value| value > self.limit) {
            return Err(WorkBudgetExhaustion {
                resource: self.resource,
                consumed: self.consumed,
                requested,
                limit: self.limit,
            });
        }
        self.consumed = next.expect("checked above");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_charge_is_structured_and_does_not_mutate_counter() {
        let mut account = WorkAccount::new(WorkResource::SemanticValuationRows, 10);
        account.try_charge(7).expect("first unit fits");
        assert_eq!(
            account.try_charge(4),
            Err(WorkBudgetExhaustion {
                resource: WorkResource::SemanticValuationRows,
                consumed: 7,
                requested: 4,
                limit: 10,
            })
        );
        assert_eq!(account.consumed(), 7);
        assert_eq!(account.remaining(), 3);
    }
}
