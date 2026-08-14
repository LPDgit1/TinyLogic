/** Pure Phase 7 workspace/file lifecycle, independent from Svelte and Tauri. */

export type WorkspaceAction = "new" | "open" | "close";
export type UnsavedDecision = "save" | "discard" | "cancel";
export type OperationOutcome = "success" | "cancelled" | "failure";
export type FileOperationKind =
  | "save"
  | "importLogic"
  | "exportLogic"
  | "exportMarkdown"
  | "planTruthTable"
  | "exportTruthTable"
  | "exportFuzzy";

export type WorkspaceMutationKind =
  | "formula"
  | "comparisonFormula"
  | "semantics"
  | "assignments"
  | "customLogicDraft"
  | "customLogicApply"
  | "synthesisConfiguration"
  | "pinnedCandidate"
  | "fuzzyConfiguration"
  | "navigation"
  | "advancedMode"
  | "inspectedOperator";

export interface ActiveOperation {
  readonly id: number;
  readonly kind: FileOperationKind | "new" | "open" | "exit";
}

export interface WorkspaceLifecycleState {
  readonly dirty: boolean;
  readonly status: "idle" | "confirming" | "saving" | "acting" | "file";
  readonly pendingAction: WorkspaceAction | null;
  readonly activeOperation: ActiveOperation | null;
  readonly nextOperationId: number;
}

export type LifecycleEffect =
  | { readonly type: "confirm"; readonly action: WorkspaceAction }
  | { readonly type: "save"; readonly action: WorkspaceAction; readonly operationId: number }
  | { readonly type: "act"; readonly action: WorkspaceAction; readonly operationId: number };

export interface LifecycleTransition {
  readonly state: WorkspaceLifecycleState;
  readonly effect: LifecycleEffect | null;
  readonly accepted: boolean;
  readonly reason: "busy" | "notConfirming" | "staleCompletion" | null;
  readonly dismissAuxiliaryOverlays: boolean;
}

export function createWorkspaceLifecycleState(dirty = false): WorkspaceLifecycleState {
  return { dirty, status: "idle", pendingAction: null, activeOperation: null, nextOperationId: 1 };
}

export function mutationRequiresSaveGuard(kind: WorkspaceMutationKind): boolean {
  return !["navigation", "advancedMode", "inspectedOperator"].includes(kind);
}

export function markWorkspaceAuthoringDirty(state: WorkspaceLifecycleState): WorkspaceLifecycleState {
  return state.dirty ? state : { ...state, dirty: true };
}

export function markWorkspaceSaved(state: WorkspaceLifecycleState): WorkspaceLifecycleState {
  return state.dirty ? { ...state, dirty: false } : state;
}

export function requestWorkspaceAction(
  state: WorkspaceLifecycleState,
  action: WorkspaceAction,
  options: { readonly auxiliaryOverlayOpen?: boolean } = {},
): LifecycleTransition {
  if (state.status !== "idle" || state.activeOperation !== null) return rejected(state, "busy");
  const dismiss = options.auxiliaryOverlayOpen === true;
  if (state.dirty) {
    return accepted(
      { ...state, status: "confirming", pendingAction: action },
      { type: "confirm", action },
      dismiss,
    );
  }
  return { ...startAction(state, action), dismissAuxiliaryOverlays: dismiss };
}

export function decideUnsavedChanges(
  state: WorkspaceLifecycleState,
  decision: UnsavedDecision,
): LifecycleTransition {
  if (state.status !== "confirming" || state.pendingAction === null) {
    return rejected(state, "notConfirming");
  }
  if (decision === "cancel") {
    return accepted({ ...state, status: "idle", pendingAction: null }, null, false);
  }
  if (decision === "discard") return startAction(state, state.pendingAction);

  const operation = allocateOperation(state, "save");
  return accepted(
    { ...state, status: "saving", activeOperation: operation.value, nextOperationId: operation.nextId },
    { type: "save", action: state.pendingAction, operationId: operation.value.id },
    false,
  );
}

export function completeLifecycleSave(
  state: WorkspaceLifecycleState,
  operationId: number,
  outcome: OperationOutcome,
): LifecycleTransition {
  if (!matches(state, operationId, "save")) return rejected(state, "staleCompletion");
  if (outcome !== "success") {
    return accepted({ ...state, status: "confirming", activeOperation: null }, null, false);
  }
  const action = state.pendingAction;
  if (action === null) return rejected(state, "staleCompletion");
  return startAction({ ...state, dirty: false, activeOperation: null }, action);
}

export function completeWorkspaceAction(
  state: WorkspaceLifecycleState,
  operationId: number,
  outcome: OperationOutcome,
): LifecycleTransition {
  const operation = state.activeOperation;
  if (state.status !== "acting" || operation === null || operation.id !== operationId ||
      !["new", "open", "exit"].includes(operation.kind)) {
    return rejected(state, "staleCompletion");
  }
  const replacedWorkspace = outcome === "success" && operation.kind !== "exit";
  return accepted(
    {
      ...state,
      dirty: replacedWorkspace ? false : state.dirty,
      status: "idle",
      pendingAction: null,
      activeOperation: null,
    },
    null,
    false,
  );
}

export function beginFileOperation(
  state: WorkspaceLifecycleState,
  kind: FileOperationKind,
): LifecycleTransition {
  if (state.status !== "idle" || state.activeOperation !== null) return rejected(state, "busy");
  const operation = allocateOperation(state, kind);
  return accepted(
    { ...state, status: "file", activeOperation: operation.value, nextOperationId: operation.nextId },
    null,
    false,
  );
}

export function completeFileOperation(
  state: WorkspaceLifecycleState,
  operationId: number,
): LifecycleTransition {
  if (state.status !== "file" || state.activeOperation?.id !== operationId) {
    return rejected(state, "staleCompletion");
  }
  return accepted({ ...state, status: "idle", activeOperation: null }, null, false);
}

export function lifecycleBusy(state: WorkspaceLifecycleState): boolean {
  return state.status !== "idle" || state.activeOperation !== null;
}

function startAction(state: WorkspaceLifecycleState, action: WorkspaceAction): LifecycleTransition {
  const operation = allocateOperation(state, action === "close" ? "exit" : action);
  return accepted(
    {
      ...state,
      status: "acting",
      pendingAction: action,
      activeOperation: operation.value,
      nextOperationId: operation.nextId,
    },
    { type: "act", action, operationId: operation.value.id },
    false,
  );
}

function allocateOperation(state: WorkspaceLifecycleState, kind: ActiveOperation["kind"]): {
  readonly value: ActiveOperation;
  readonly nextId: number;
} {
  return { value: { id: state.nextOperationId, kind }, nextId: state.nextOperationId + 1 };
}

function matches(state: WorkspaceLifecycleState, id: number, kind: ActiveOperation["kind"]): boolean {
  return state.activeOperation?.id === id && state.activeOperation.kind === kind;
}

function accepted(
  state: WorkspaceLifecycleState,
  effect: LifecycleEffect | null,
  dismissAuxiliaryOverlays: boolean,
): LifecycleTransition {
  return { state, effect, accepted: true, reason: null, dismissAuxiliaryOverlays };
}

function rejected(
  state: WorkspaceLifecycleState,
  reason: Exclude<LifecycleTransition["reason"], null>,
): LifecycleTransition {
  return { state, effect: null, accepted: false, reason, dismissAuxiliaryOverlays: false };
}
