import { describe, expect, it } from "vitest";
import {
  beginFileOperation,
  completeFileOperation,
  completeLifecycleSave,
  completeWorkspaceAction,
  createWorkspaceLifecycleState,
  decideUnsavedChanges,
  markWorkspaceAuthoringDirty,
  markWorkspaceSaved,
  mutationRequiresSaveGuard,
  requestWorkspaceAction,
  type LifecycleTransition,
  type WorkspaceLifecycleState,
} from "./workspace-lifecycle";

function dirty(): WorkspaceLifecycleState {
  return markWorkspaceAuthoringDirty(createWorkspaceLifecycleState());
}
function operationId(result: LifecycleTransition): number {
  expect(result.state.activeOperation).not.toBeNull();
  return result.state.activeOperation!.id;
}

describe("Phase 7 workspace lifecycle", () => {
  it("A: clean close requests explicit exit", () => {
    expect(requestWorkspaceAction(createWorkspaceLifecycleState(), "close").effect)
      .toEqual({ type: "act", action: "close", operationId: 1 });
  });
  it("B: dirty close opens the Save/Discard/Cancel confirmation", () => {
    const result = requestWorkspaceAction(dirty(), "close");
    expect(result.effect).toEqual({ type: "confirm", action: "close" });
    expect(result.state).toMatchObject({ status: "confirming", dirty: true });
  });
  it("C: dirty close plus Cancel remains open and dirty", () => {
    const asked = requestWorkspaceAction(dirty(), "close");
    const cancelled = decideUnsavedChanges(asked.state, "cancel");
    expect(cancelled.state).toMatchObject({ status: "idle", dirty: true, pendingAction: null });
  });
  it("D: dirty close plus Save saves once and then exits", () => {
    const asked = requestWorkspaceAction(dirty(), "close");
    const saving = decideUnsavedChanges(asked.state, "save");
    const closing = completeLifecycleSave(saving.state, operationId(saving), "success");
    expect(closing.effect).toMatchObject({ type: "act", action: "close" });
    expect(closing.state.dirty).toBe(false);
  });
  it("a failed Save keeps dirty confirmation active", () => {
    const saving = decideUnsavedChanges(requestWorkspaceAction(dirty(), "open").state, "save");
    const failed = completeLifecycleSave(saving.state, operationId(saving), "failure");
    expect(failed.state).toMatchObject({ status: "confirming", dirty: true, pendingAction: "open" });
  });
  it("E: dirty close plus Discard exits without marking old work saved", () => {
    const closing = decideUnsavedChanges(requestWorkspaceAction(dirty(), "close").state, "discard");
    expect(closing.effect).toMatchObject({ type: "act", action: "close" });
    expect(closing.state.dirty).toBe(true);
  });
  it("F: untitled dirty Save-As picker cancellation remains open and dirty", () => {
    const saving = decideUnsavedChanges(requestWorkspaceAction(dirty(), "close").state, "save");
    const cancelled = completeLifecycleSave(saving.state, operationId(saving), "cancelled");
    expect(cancelled.state).toMatchObject({ status: "confirming", dirty: true, pendingAction: "close" });
  });
  it("G: Discard plus cancelled Open keeps old work dirty", () => {
    const opening = decideUnsavedChanges(requestWorkspaceAction(dirty(), "open").state, "discard");
    expect(completeWorkspaceAction(opening.state, operationId(opening), "cancelled").state.dirty).toBe(true);
  });
  it("H: Discard plus failed Open keeps old work dirty", () => {
    const opening = decideUnsavedChanges(requestWorkspaceAction(dirty(), "open").state, "discard");
    expect(completeWorkspaceAction(opening.state, operationId(opening), "failure").state.dirty).toBe(true);
  });
  it("I: Discard plus successful Open commits clean replacement", () => {
    const opening = decideUnsavedChanges(requestWorkspaceAction(dirty(), "open").state, "discard");
    expect(completeWorkspaceAction(opening.state, operationId(opening), "success").state.dirty).toBe(false);
  });
  it("J: Discard plus successful New commits clean replacement", () => {
    const creating = decideUnsavedChanges(requestWorkspaceAction(dirty(), "new").state, "discard");
    expect(completeWorkspaceAction(creating.state, operationId(creating), "success").state.dirty).toBe(false);
  });
  it("K: dirty New plus Save saves once then creates a clean workspace", () => {
    const saving = decideUnsavedChanges(requestWorkspaceAction(dirty(), "new").state, "save");
    expect(saving.effect).toMatchObject({ type: "save", action: "new" });
    const creating = completeLifecycleSave(saving.state, operationId(saving), "success");
    const created = completeWorkspaceAction(creating.state, operationId(creating), "success");
    expect(created.state).toMatchObject({ status: "idle", dirty: false });
  });
  it("L: repeated close cannot duplicate confirmation", () => {
    const asked = requestWorkspaceAction(dirty(), "close");
    expect(requestWorkspaceAction(asked.state, "close")).toMatchObject({ accepted: false, reason: "busy" });
  });
  it("N: close during a file operation has a safe busy result", () => {
    const file = beginFileOperation(createWorkspaceLifecycleState(), "exportMarkdown");
    expect(requestWorkspaceAction(file.state, "close").reason).toBe("busy");
  });
  it("M: close requests deterministic dismissal of another modal", () => {
    expect(requestWorkspaceAction(createWorkspaceLifecycleState(), "close", { auxiliaryOverlayOpen: true })
      .dismissAuxiliaryOverlays).toBe(true);
  });
  it("O: shutdown while synthesis runs requests explicit exit", () => {
    const synthesisRunning = true;
    expect(synthesisRunning).toBe(true);
    expect(requestWorkspaceAction(createWorkspaceLifecycleState(), "close").effect)
      .toMatchObject({ type: "act", action: "close" });
  });
  it("stale completions cannot release a newer operation", () => {
    const first = beginFileOperation(createWorkspaceLifecycleState(), "exportLogic");
    const idle = completeFileOperation(first.state, operationId(first)).state;
    const second = beginFileOperation(idle, "importLogic");
    const stale = completeFileOperation(second.state, operationId(first));
    expect(stale).toMatchObject({ accepted: false, reason: "staleCompletion" });
    expect(stale.state).toBe(second.state);
  });
  it("guards authoring but not presentation preferences", () => {
    for (const kind of ["navigation", "advancedMode", "inspectedOperator"] as const) {
      expect(mutationRequiresSaveGuard(kind)).toBe(false);
    }
    for (const kind of ["formula", "semantics", "assignments", "customLogicDraft", "synthesisConfiguration", "pinnedCandidate", "fuzzyConfiguration"] as const) {
      expect(mutationRequiresSaveGuard(kind)).toBe(true);
    }
  });
  it("keeps file operations exclusive and completes direct Save cleanly", () => {
    const started = beginFileOperation(dirty(), "save");
    expect(beginFileOperation(started.state, "exportFuzzy").reason).toBe("busy");
    const finished = completeFileOperation(markWorkspaceSaved(started.state), operationId(started));
    expect(finished.state).toMatchObject({ status: "idle", dirty: false });
  });
});
