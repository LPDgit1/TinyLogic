# Finite Bit-Slicing Investigation

Phase 3 does not add a production bit-sliced finite evaluator. This note
records a plausible future architecture without committing TinyLogic to a
circuit synthesizer prematurely.

## Representation

One bit position continues to represent one valuation. A finite truth value is
stored in binary across parallel `u64` planes:

- up to 4 truth values require 2 planes per register;
- up to 8 truth values require 3 planes per register; and
- in general, `ceil(log2(k))` planes encode a `k`-valued domain.

Lane zero must remain the earliest assignment row, and a final active mask must
exclude inactive lanes in a partial block. Non-power-of-two domains leave some
binary encodings invalid; generated circuits must never treat those encodings
as legitimate runtime values.

## Compiling arbitrary connective tables

For each output plane, a finite connective table defines a Boolean function of
the input planes. A unary operator over `b` planes has `b` Boolean inputs; a
binary operator has `2b`. The most direct correct compilation is a
sum-of-products circuit:

1. construct an equality mask for every valid input value;
2. combine the relevant masks for each input tuple;
3. OR tuple masks into every output plane whose table result has that bit set.

This maps any validated `FiniteLogic` table exactly, including primitive
`Implies` and `Iff`, and is practical as a reference circuit for very small
domains. It may contain redundant terms. Possible later minimizers include
Quine-McCluskey for tiny operators, BDD-based synthesis, direct Boolean
minimization, or deterministic heuristic circuit rewriting. A future phase
should benchmark circuit construction, cached circuit size, word execution,
and block preparation before choosing among them.

Circuits would be compiled from the immutable validated logic, cached per
operator/logic identity, and executed over plane registers for the existing
`CompiledFormula`. This keeps semantic identities in the backend and does not
rewrite the structural IR.

## Queries and witnesses

Raw finite equivalence would OR the XOR of corresponding output planes, mask
inactive lanes, and choose the first set lane. Validity would synthesize a
designated-value mask by OR-ing equality masks for every designated ID. The
first non-designated lane would be reconstructed through the existing
`AssignmentSpace` row mapping, preserving exact witness order and raw values.

## Required proof obligations for a future prototype

- Exhaustively compare every synthesized unary/binary circuit cell with the
  source `FiniteLogic` table, including non-power-of-two domains.
- Cross-validate complete block vectors, validity witnesses, equivalence
  witnesses, raw results, constants, and partial blocks against the scalar
  finite evaluator.
- Bound circuit size and cache memory before accepting user-edited matrices.
- Retain the scalar checked evaluator and random-access Query API as the
  reference and fallback paths.
- Keep any first prototype benchmark/test-only until repeatable measurements
  justify a production selection rule.

The current dense-table scalar backend is small, validated, and measured. A
complex finite circuit compiler would add substantially more correctness and
resource-policy surface, so it is deliberately deferred beyond Phase 3.
