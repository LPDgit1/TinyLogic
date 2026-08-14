# TinyLogic

**A local computational laboratory for finite and non-classical logics**

By **Luca Pezzullo**.

TinyLogic is an open-source computational laboratory for exploring propositional semantics, with a particular focus on **finite many-valued and non-classical logics**. It also supports classical Boolean and fuzzy semantics.

Rather than treating a logic only as a fixed collection of truth tables, TinyLogic makes the semantics itself an object of exploration: truth tables can be inspected, modified, compared, perturbed, searched, and analyzed as part of a structured semantic landscape.

> **What happens if you change one cell of a logic?**
> TinyLogic lets you explore the answer computationally.

## Try TinyLogic

**Explore it online**
https://tinylogic-online.lucapezzullo.chatgpt.site/

**Download the Windows desktop application**
https://github.com/LPDgit1/TinyLogic/releases

The online version is the quickest way to inspect the interface and try TinyLogic in a browser. The desktop application is the reference local version for the complete research workflow and runs without cloud services or remote APIs during normal use.

> **Windows note:** the current installer is not code-signed, so Windows may display a SmartScreen or unknown-publisher warning.

---

## Why TinyLogic?

Many logic tools begin with formulas and ask:

> What does this formula evaluate to?

TinyLogic also asks:

* What happens when the **semantics itself** is locally modified?
* Which truth-table cells are critical for a logical property?
* What is the nearest semantic change that repairs a failed property?
* How many elementary mutations separate two finite logics?
* Can a shortest semantic repair path be certified?
* Does a truth function induce a genuine partial order?
* Can that order be certified before drawing its Hasse diagram?
* What structure emerges from a finite observed population of related logics?
* Can the computational experiment be saved and reproduced later?

TinyLogic is therefore intended not only as a calculator, but as a small **experimental laboratory for logical semantics**.

Its core design idea is:

> **Formula compiled once; semantics swapped.**

---

# Main capabilities

## Workbench and truth tables

TinyLogic parses propositional formulas using the primitive operators:

* NOT
* AND
* OR
* IMPLIES
* IFF

plus visible derived macros such as NAND, NOR, XOR and XNOR.

It supports ASCII, Unicode and the documented LaTeX-style aliases for the core syntax.

The same compiled formula can be evaluated under:

* classical Boolean semantics;
* finite many-valued semantics;
* fuzzy semantics.

TinyLogic provides truth tables, validity, raw-value semantic equivalence, deterministic counterexamples and witnesses, and evaluation traces.

A useful distinction is explicit throughout the application:

* **validity** means designated on every valuation;
* **equivalence** means the same raw truth value on every valuation.

Designation is separate from raw truth-value identity.

## Finite non-classical logics

Built-in finite systems include:

* Classical logic;
* Strong Kleene **K3**;
* Priest's **LP**;
* Łukasiewicz **L3**.

The **Matrix Editor** also supports user-defined finite logics with explicit truth values, designation, constants and primitive connective tables.

See [MATRIX_EDITOR.md](MATRIX_EDITOR.md).

## Logic Lab

Logic Lab analyzes algebraic and semantic properties of finite logical systems, including properties such as commutativity, associativity, idempotence, absorption, De Morgan laws and selected classical principles.

When a property fails, TinyLogic attempts to provide a concrete witness rather than only returning a Boolean result.

Logic Lab also provides formula inspection, evaluation traces, Logic Diff, exact small-domain isomorphism and bounded separator search.

See [LABORATORY.md](LABORATORY.md).

## Synthesis

TinyLogic can perform bounded searches for finite truth functions satisfying selected constraints. Candidate operations are subsequently checked by the semantic engine.

See [SYNTHESIS.md](SYNTHESIS.md).

## Fuzzy semantics

TinyLogic has a separate checked `f64` backend over `[0,1]` with four explicit families:

* Zadeh / Kleene-Dienes;
* Łukasiewicz weak;
* Łukasiewicz strong;
* Gödel.

It supports scalar and bounded batch evaluation, traces, curves, heatmaps and sampled one- and two-dimensional exploration.

> Fuzzy grids are finite numerical samples: they are exploration, not proofs of universal properties over the continuum.

See [FUZZY.md](FUZZY.md).

---

# Logic Landscape

**Logic Landscape 0.6** is a separate research layer built on TinyLogic's finite semantic engine.

It treats a finite logic as a point inside a space of nearby semantic systems. Elementary mutations can modify a connective-table cell or, where allowed, a designation choice. Exact canonicalization up to finite-logic isomorphism prevents mere renamings of truth values from being counted as genuinely different systems.

## 1. Sensitivity

Explore the complete radius-one neighborhood of a finite logic.

TinyLogic distinguishes:

* property preservation;
* property breaking;
* property repair;
* persistence of failure;
* designation sensitivity.

This supports the **Impact Map**, **Fragility Map** and **Repair Map**.

> Which local changes to this semantics matter?

## 2. Paths and minimal semantic repair

TinyLogic can perform bounded deterministic breadth-first search over canonical classes of finite logics.

It can search for:

* canonical classes within a completed radius;
* the nearest break of a property;
* the nearest repair of a property;
* repairs preserving selected existing properties;
* the nearest target logic up to exact finite-logic isomorphism.

For mutation model $M$, the Landscape distance $d_M(A,B)$ is the minimum number of permitted elementary semantic mutations needed to move from canonical logic $A$ to canonical logic $B$.

When the BFS completeness conditions justify the claim, TinyLogic reports a **certified shortest mutation path**.

> **Shortest means shortest under the selected mutation model.**

The interface also distinguishes a completely explored radius from one that has only been partially reached.

## 3. Certified orders and Hasse diagrams

TinyLogic can test whether AND and OR induce genuine algebraic orders.

For a candidate meet operation:

$$
a \leq b \quad\Longleftrightarrow\quad a \land b = a
$$

and for a candidate join operation:

$$
a \leq b \quad\Longleftrightarrow\quad a \lor b = b.
$$

Before displaying a Hasse diagram, TinyLogic verifies the relevant algebraic conditions and independently checks reflexivity, antisymmetry and transitivity. For compatible AND/OR operations it can also certify a lattice structure.

> **The order is certified first; the Hasse diagram is derived second.**

## 4. Formal Concept Analysis

TinyLogic can build a bounded formal context

$$
K=(G,M,I)
$$

from a finite set of **observed canonical logics** and a selected set of versioned semantic properties.

It can compute:

* the formal-context matrix;
* formal concepts;
* extents and intents;
* the concept order;
* cover relations;
* a concept-lattice Hasse view when the complete result remains readable.

> **The resulting concept lattice describes the selected observed context under the selected properties. It is not a universal lattice of all logics.**

See [LANDSCAPE.md](LANDSCAPE.md) for the mathematical model, bounds and verification boundary.

---

# Reproducible research records

TinyLogic analyses can be saved as local `.tinylogic-research` files.

A research record separates:

* the **recipe** — what must be computed;
* the **recorded evidence** — what the original execution produced.

Compatible records can later be reopened and replayed through the same computational engines.

TinyLogic distinguishes:

* **Reproduced** — compatible replay gives the recorded semantic evidence;
* **Different** — replay completes but relevant evidence differs;
* **Exact replay unavailable** — required semantic/profile versions are incompatible;
* **Re-analysis under current version** — the original recipe is deliberately executed using the current implementation.

> **Re-analysis under different semantic versions is not the same as exact reproduction.**

Research records are local bounded data files and contain no executable content.

---

# Reproducible examples

The source / complete release package contains four curated examples under [**examples/research/**](examples/research/README.md).

Each includes a TinyLogic-generated `.tinylogic-research` record and a human-readable Markdown report.

The examples illustrate:

1. **Designation vs. algebra** — K3 and LP;
2. **Minimal semantic repair** — repairing a failed principle through a certified shortest mutation;
3. **Certified order / Hasse structure** — certification before visualization;
4. **Observed logics / concept lattice** — FCA over an explicit finite observed context.

The committed records are intended both as demonstrations and as reproducible starting points for further experiments.

---

# What TinyLogic is — and is not

TinyLogic is primarily a:

> **computational laboratory for propositional semantics.**

It is not intended to replace:

* Prolog;
* a general SAT/SMT solver;
* an automated theorem prover;
* a proof assistant;
* a general symbolic-mathematics system.

Its emphasis is instead on explicit semantics, exhaustive finite evaluation where feasible, deterministic witnesses, bounded interpretable search, structural analysis and reproducible computational experiments.

---

# Design principles

* **Small semantic kernel.** The dependency-free Rust core remains the semantic authority.
* **Semantics-neutral compilation.** The parser, AST, compiler and `CompiledFormula` do not contain a chosen semantics.
* **Explicit semantics.** Truth values, designation, constants and connective matrices are represented directly.
* **Exhaustive verification where feasible.** Finite domains are deliberately bounded.
* **Canonicalization.** Small finite logics can be compared up to exact truth-value isomorphism.
* **Bounded search.** Landscape exploration has explicit resource limits and completion status.
* **Certification before visualization.** Order and lattice diagrams require prior certification.
* **Reproducibility.** Research records preserve recipe and evidence separately.
* **Local first.** Normal computation does not depend on telemetry, cloud databases or runtime APIs.

---

# Desktop application

The desktop application uses:

* **Rust**;
* **Tauri 2**;
* **TypeScript**;
* **Svelte 5 / Vite**.

Its main areas are:

* **EXPLORE:** Workbench, Truth Table, Structure;
* **ANALYZE:** Compare, Logic Lab;
* **BUILD:** Matrix Editor, Synthesis;
* **FUZZY:** Fuzzy Lab;
* **LANDSCAPE:** Sensitivity, Paths, Order, Concepts.

It also provides an optional Tutorial, contextual Help, versioned `.tinylogic` workspaces, portable `.tinylogic-logic` files, Markdown/CSV export and `.tinylogic-research` records.

See [DESKTOP.md](DESKTOP.md), [WORKSPACE_FORMAT.md](WORKSPACE_FORMAT.md) and [EXPORT.md](EXPORT.md).

---

# Build locally

## Core library and CLI

Install a stable Rust toolchain and run from the repository root:

```text
cargo test
cargo build --release
```

On Windows the resulting executable is:

```text
target\release\tinylogic.exe
```

The TinyLogic core has no third-party crate dependencies and performs no network, cloud, telemetry or database access.

## Desktop application

The current desktop build requires:

* Rust 1.88 or newer;
* Node.js 24 or newer;
* pnpm 11.7.0;
* Windows WebView2 / Tauri build prerequisites.

From `desktop/`:

```text
pnpm install --frozen-lockfile
pnpm check
pnpm test
pnpm tauri dev
pnpm tauri build
```

The first dependency installation normally requires registry access unless the Cargo and pnpm caches are already populated. Runtime use itself remains local.

See [DESKTOP.md](DESKTOP.md) for detailed build information.

---

# Computational bounds and interpretation

TinyLogic deliberately uses explicit computational limits rather than presenting bounded computation as universal proof.

This applies, among other things, to:

* exhaustive validity/equivalence queries;
* truth-table pages;
* finite synthesis;
* fuzzy sampling;
* Landscape multi-radius searches;
* FCA contexts and concept counts;
* research-record file sizes.

These bounds are part of the scientific interpretation of a result, not merely implementation details.

For exact limits, see [DESKTOP.md](DESKTOP.md), [SYNTHESIS.md](SYNTHESIS.md), [FUZZY.md](FUZZY.md) and [LANDSCAPE.md](LANDSCAPE.md).

---

# Documentation

* [ARCHITECTURE.md](ARCHITECTURE.md) — implementation and dependency boundaries;
* [BENCHMARKS.md](BENCHMARKS.md) — reproducible performance measurements;
* [DESKTOP.md](DESKTOP.md) — desktop architecture, build and security details;
* [EXPORT.md](EXPORT.md) — save/export formats and bounds;
* [FUZZY.md](FUZZY.md) — fuzzy families and sampling limits;
* [LABORATORY.md](LABORATORY.md) — Logic Lab definitions;
* [LANDSCAPE.md](LANDSCAPE.md) — Logic Landscape model and workflows;
* [MATRIX_EDITOR.md](MATRIX_EDITOR.md) — custom finite-logic editing;
* [SYNTHESIS.md](SYNTHESIS.md) — bounded synthesis;
* [WORKSPACE_FORMAT.md](WORKSPACE_FORMAT.md) — persistence format;
* [CHANGELOG.md](CHANGELOG.md) — version history;
* [ROADMAP.md](ROADMAP.md) — project roadmap;
* [RELEASE_CANDIDATE_REPORT.md](RELEASE_CANDIDATE_REPORT.md) — RC verification evidence.

Historical development reports are retained separately under `docs/development-history/` in the public repository.

---

# Current status

**TinyLogic 1.0 — Release Candidate**
**Logic Landscape 0.6**

The current Release Candidate has undergone extensive automated regression testing and focused native desktop verification.

External testing is welcome, especially:

* mathematical counterexamples;
* unexpected semantic behavior;
* incorrect certifications;
* reproducibility failures;
* UI/UX problems;
* interesting finite logics to test;
* research questions that expose useful limitations.

Please use **GitHub Issues** for reproducible bugs and suggestions.

---

# Quick links

**Try online**
https://tinylogic-online.lucapezzullo.chatgpt.site/

**Windows releases**
https://github.com/LPDgit1/TinyLogic/releases

**Source repository**
https://github.com/LPDgit1/TinyLogic

---

# Citation

Citation metadata is provided in [CITATION.cff](CITATION.cff).

If TinyLogic is useful in research, teaching or published work, citation is appreciated.

---

# License

TinyLogic is available under either the **MIT License** or **Apache License 2.0**, at your option.

See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).

---

# Disclaimer

TinyLogic is provided as-is, without warranties as to accuracy, reliability, completeness or fitness for any particular purpose. The author accepts no responsibility for decisions, results, losses or damages arising from the use of the software or its computations, to the extent permitted by applicable law.

Results from bounded searches, sampled fuzzy grids and finite property corpora are computational evidence within their stated scope and bounds, not automatically universal mathematical proofs.

---

**TinyLogic — A local computational laboratory for finite and non-classical logics**

Desktop application · open source · reproducible research records · online exploration
