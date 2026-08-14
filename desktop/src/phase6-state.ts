/**
 * Pure presentation state introduced in Phase 6.
 *
 * This module deliberately has no Svelte or Tauri dependency.  It keeps the
 * interaction rules testable without duplicating any logical semantics in the
 * frontend.
 */

export type NavigationGroupId = "EXPLORE" | "ANALYZE" | "BUILD" | "FUZZY";

export type SectionId =
  | "workbench"
  | "table"
  | "structure"
  | "compare"
  | "logic"
  | "editor"
  | "synthesis"
  | "fuzzy";

export interface SectionMetadata {
  readonly id: SectionId;
  readonly label: string;
  readonly group: NavigationGroupId;
  readonly description: string;
  readonly formulaWorkspace: "full" | "context";
  readonly semantics: "finite" | "fuzzy";
}

export interface NavigationGroup {
  readonly id: NavigationGroupId;
  readonly label: string;
  readonly sections: readonly SectionMetadata[];
}

export const SECTION_METADATA: Readonly<Record<SectionId, SectionMetadata>> = {
  workbench: {
    id: "workbench",
    label: "Workbench",
    group: "EXPLORE",
    description: "Edit and evaluate the current formula.",
    formulaWorkspace: "full",
    semantics: "finite",
  },
  table: {
    id: "table",
    label: "Truth Table",
    group: "EXPLORE",
    description: "Inspect finite assignments and witnesses.",
    formulaWorkspace: "context",
    semantics: "finite",
  },
  structure: {
    id: "structure",
    label: "Structure",
    group: "EXPLORE",
    description: "Inspect the parsed formula structure and evaluation trace.",
    formulaWorkspace: "context",
    semantics: "finite",
  },
  compare: {
    id: "compare",
    label: "Compare",
    group: "ANALYZE",
    description: "Compare formulas and finite semantics.",
    formulaWorkspace: "context",
    semantics: "finite",
  },
  logic: {
    id: "logic",
    label: "Logic Lab",
    group: "ANALYZE",
    description: "Analyze algebraic properties of a finite logic.",
    formulaWorkspace: "context",
    semantics: "finite",
  },
  editor: {
    id: "editor",
    label: "Matrix Editor",
    group: "BUILD",
    description: "Build and validate finite truth-value matrices.",
    formulaWorkspace: "context",
    semantics: "finite",
  },
  synthesis: {
    id: "synthesis",
    label: "Synthesis",
    group: "BUILD",
    description: "Search a bounded finite-algebra completion problem.",
    formulaWorkspace: "context",
    semantics: "finite",
  },
  fuzzy: {
    id: "fuzzy",
    label: "Fuzzy Lab",
    group: "FUZZY",
    description: "Explore continuous fuzzy semantics on sampled grids.",
    formulaWorkspace: "context",
    semantics: "fuzzy",
  },
};

export const NAVIGATION_GROUPS: readonly NavigationGroup[] = [
  navigationGroup("EXPLORE", ["workbench", "table", "structure"]),
  navigationGroup("ANALYZE", ["compare", "logic"]),
  navigationGroup("BUILD", ["editor", "synthesis"]),
  navigationGroup("FUZZY", ["fuzzy"]),
];

export function sectionMetadata(section: SectionId): SectionMetadata {
  return SECTION_METADATA[section];
}

export interface SectionNavigationRequest {
  readonly section: SectionId;
  readonly switchToFiniteSemantics: boolean;
}

/**
 * Truth Table is a finite-semantics view. When it is requested while the
 * current semantics are fuzzy, keep the requested destination and let the
 * caller restore the last finite logic before loading the table. This avoids
 * silently replacing the destination with Fuzzy Lab.
 */
export function resolveSectionNavigation(
  section: SectionId,
  fuzzySelected: boolean,
): SectionNavigationRequest {
  return {
    section,
    switchToFiniteSemantics: fuzzySelected && section === "table",
  };
}

function navigationGroup(
  id: NavigationGroupId,
  sectionIds: readonly SectionId[],
): NavigationGroup {
  return {
    id,
    label: id,
    sections: sectionIds.map((section) => SECTION_METADATA[section]),
  };
}

export const MATRIX_EDITOR_HISTORY_LIMIT = 100;

/**
 * An immutable zipper around draft snapshots. Snapshot values themselves must
 * be treated as immutable by the caller.
 */
export interface BoundedHistory<T> {
  readonly past: readonly T[];
  readonly present: T;
  readonly future: readonly T[];
  readonly limit: number;
}

export function createBoundedHistory<T>(
  initial: T,
  limit = MATRIX_EDITOR_HISTORY_LIMIT,
): BoundedHistory<T> {
  return { past: [], present: initial, future: [], limit: normalizeHistoryLimit(limit) };
}

export function recordHistory<T>(
  history: BoundedHistory<T>,
  snapshot: T,
  equal: (left: T, right: T) => boolean = Object.is,
): BoundedHistory<T> {
  if (equal(history.present, snapshot)) return history;

  return {
    past: [...history.past, history.present].slice(-history.limit),
    present: snapshot,
    future: [],
    limit: history.limit,
  };
}

export function undoHistory<T>(history: BoundedHistory<T>): BoundedHistory<T> {
  const previous = history.past.at(-1);
  if (previous === undefined) return history;

  return {
    past: history.past.slice(0, -1),
    present: previous,
    future: [history.present, ...history.future].slice(0, history.limit),
    limit: history.limit,
  };
}

export function redoHistory<T>(history: BoundedHistory<T>): BoundedHistory<T> {
  const next = history.future[0];
  if (next === undefined) return history;

  return {
    past: [...history.past, history.present].slice(-history.limit),
    present: next,
    future: history.future.slice(1),
    limit: history.limit,
  };
}

export function resetHistory<T>(
  history: BoundedHistory<T>,
  snapshot: T,
): BoundedHistory<T> {
  return createBoundedHistory(snapshot, history.limit);
}

export function canUndo<T>(history: BoundedHistory<T>): boolean {
  return history.past.length > 0;
}

export function canRedo<T>(history: BoundedHistory<T>): boolean {
  return history.future.length > 0;
}

function normalizeHistoryLimit(limit: number): number {
  return Number.isFinite(limit) ? Math.max(1, Math.trunc(limit)) : MATRIX_EDITOR_HISTORY_LIMIT;
}

export const TUTORIAL_STEP_COUNT = 4 as const;
export type TutorialStep = 1 | 2 | 3 | 4;
export type TutorialPhase = "first-run-offer" | "idle" | "running";

export interface TutorialPreference {
  readonly automaticallyPresent: boolean;
  readonly firstRunOfferSeen: boolean;
}

export const DEFAULT_TUTORIAL_PREFERENCE: TutorialPreference = Object.freeze({
  automaticallyPresent: true,
  firstRunOfferSeen: false,
});

export interface TutorialState<WorkspaceToken> {
  readonly phase: TutorialPhase;
  readonly step: TutorialStep | null;
  readonly source: "automatic" | "manual" | null;
  readonly preference: TutorialPreference;
  /** Opaque identity for the real workspace that must survive tutorial use. */
  readonly workspaceToken: WorkspaceToken;
}

export type TutorialEvent =
  | { readonly type: "start" }
  | { readonly type: "skip" }
  | { readonly type: "next" }
  | { readonly type: "back" }
  | { readonly type: "complete" }
  | { readonly type: "reopen" }
  | { readonly type: "setAutomaticPresentation"; readonly enabled: boolean };

export function createTutorialState<WorkspaceToken>(
  workspaceToken: WorkspaceToken,
  preference: TutorialPreference = DEFAULT_TUTORIAL_PREFERENCE,
): TutorialState<WorkspaceToken> {
  const shouldOffer = preference.automaticallyPresent && !preference.firstRunOfferSeen;
  return {
    phase: shouldOffer ? "first-run-offer" : "idle",
    step: null,
    source: shouldOffer ? "automatic" : null,
    preference: { ...preference },
    workspaceToken,
  };
}

export function reduceTutorialState<WorkspaceToken>(
  state: TutorialState<WorkspaceToken>,
  event: TutorialEvent,
): TutorialState<WorkspaceToken> {
  switch (event.type) {
    case "start":
      return {
        ...state,
        phase: "running",
        step: 1,
        source: state.source ?? "manual",
        preference: markFirstRunOfferSeen(state.preference),
      };
    case "skip":
    case "complete":
      return {
        ...state,
        phase: "idle",
        step: null,
        source: null,
        preference: markFirstRunOfferSeen(state.preference),
      };
    case "reopen":
      return {
        ...state,
        phase: "running",
        step: 1,
        source: "manual",
        preference: markFirstRunOfferSeen(state.preference),
      };
    case "next":
      if (state.phase !== "running" || state.step === null) return state;
      if (state.step === TUTORIAL_STEP_COUNT) {
        return { ...state, phase: "idle", step: null, source: null };
      }
      return { ...state, step: (state.step + 1) as TutorialStep };
    case "back":
      if (state.phase !== "running" || state.step === null || state.step === 1) return state;
      return { ...state, step: (state.step - 1) as TutorialStep };
    case "setAutomaticPresentation":
      return {
        ...state,
        preference: { ...state.preference, automaticallyPresent: event.enabled },
      };
  }
}

export function tutorialCanSkip(state: TutorialState<unknown>): boolean {
  return state.phase === "first-run-offer" || state.phase === "running";
}

function markFirstRunOfferSeen(preference: TutorialPreference): TutorialPreference {
  return preference.firstRunOfferSeen ? preference : { ...preference, firstRunOfferSeen: true };
}

export const DRAFT_UNAPPLIED_LABEL = "Draft has unapplied changes";
export const WORKSPACE_UNSAVED_LABEL = "Workspace has unsaved changes";
export const APPLY_ACTION_EXPLANATION =
  "Compile the current draft and make it the active runtime custom semantics.";
export const SAVE_ACTION_EXPLANATION = "Write the TinyLogic workspace to disk.";

export interface WorkspaceChangeState {
  readonly workspaceDirty: boolean;
  readonly draftUnapplied: boolean;
}

export type WorkspaceChangeEvent =
  | { readonly type: "persistableChanged" }
  | { readonly type: "draftChanged" }
  | { readonly type: "draftApplied" }
  | { readonly type: "workspaceSaved" }
  | { readonly type: "workspaceLoaded"; readonly draftUnapplied: boolean };

export interface ChangeIndicator {
  readonly kind: "draft" | "workspace";
  readonly label: string;
}

export function reduceWorkspaceChangeState(
  state: WorkspaceChangeState,
  event: WorkspaceChangeEvent,
): WorkspaceChangeState {
  switch (event.type) {
    case "persistableChanged":
      return { ...state, workspaceDirty: true };
    case "draftChanged":
      return { workspaceDirty: true, draftUnapplied: true };
    case "draftApplied":
      return { workspaceDirty: true, draftUnapplied: false };
    case "workspaceSaved":
      return { ...state, workspaceDirty: false };
    case "workspaceLoaded":
      return { workspaceDirty: false, draftUnapplied: event.draftUnapplied };
  }
}

export function changeIndicators(state: WorkspaceChangeState): readonly ChangeIndicator[] {
  return [
    ...(state.draftUnapplied
      ? [{ kind: "draft" as const, label: DRAFT_UNAPPLIED_LABEL }]
      : []),
    ...(state.workspaceDirty
      ? [{ kind: "workspace" as const, label: WORKSPACE_UNSAVED_LABEL }]
      : []),
  ];
}

export function workspaceDisplayName(
  fileName: string | null,
  state: WorkspaceChangeState,
): string {
  const name = fileName?.trim() || "Untitled.tinylogic";
  return state.workspaceDirty ? `${name} ●` : name;
}

export type FuzzyPlotDimensions = 1 | 2;

export const FUZZY_RESOLUTION = Object.freeze({
  minimum: 2,
  maximum: 201,
  oneVariableDefault: 201,
  twoVariableDefault: 101,
});

export const FUZZY_SAMPLED_ANALYSIS_LABEL = "Sampled analysis";
export const FUZZY_SAMPLING_NOTICE =
  "Values are degrees in [0,1]. The selected fuzzy family determines connective meanings. Plots are numerical samples; sampling is not mathematical proof over the continuum.";

export function normalizeFuzzyResolution(
  requested: number,
  dimensions: FuzzyPlotDimensions,
): number {
  const fallback =
    dimensions === 1 ? FUZZY_RESOLUTION.oneVariableDefault : FUZZY_RESOLUTION.twoVariableDefault;
  if (!Number.isFinite(requested)) return fallback;
  return Math.min(FUZZY_RESOLUTION.maximum, Math.max(FUZZY_RESOLUTION.minimum, Math.trunc(requested)));
}

export function fuzzyResolutionLabel(
  requested: number,
  dimensions: FuzzyPlotDimensions,
): string {
  const resolution = normalizeFuzzyResolution(requested, dimensions);
  return dimensions === 1
    ? `Resolution: ${resolution} samples`
    : `Resolution: ${resolution} × ${resolution}`;
}

export type SynthesisOutcomeStatus =
  | "running"
  | "complete"
  | "workBudgetExhausted"
  | "cancelled"
  | "failed";

export interface SynthesisOutcomeWording {
  readonly headline: string;
  readonly candidateSummary: string | null;
}

export function synthesisCandidateCountLabel(candidateCount: number): string {
  const count = normalizeCandidateCount(candidateCount);
  return `${count.toLocaleString("en-US")} ${count === 1 ? "candidate" : "candidates"} found`;
}

export function synthesisOutcomeWording(
  status: SynthesisOutcomeStatus,
  candidateCount: number,
): SynthesisOutcomeWording {
  const count = normalizeCandidateCount(candidateCount);
  const candidateSummary = count > 0 ? synthesisCandidateCountLabel(count) : null;

  switch (status) {
    case "complete":
      return {
        headline: count === 0 ? "Search complete — no solutions" : candidateSummary!,
        candidateSummary: null,
      };
    case "workBudgetExhausted":
      return { headline: "Search budget exhausted", candidateSummary };
    case "cancelled":
      return { headline: "Search cancelled", candidateSummary };
    case "running":
      return { headline: "Search in progress", candidateSummary };
    case "failed":
      return { headline: "Search failed", candidateSummary };
  }
}

function normalizeCandidateCount(candidateCount: number): number {
  return Number.isFinite(candidateCount) ? Math.max(0, Math.trunc(candidateCount)) : 0;
}
