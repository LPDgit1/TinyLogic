import { describe, expect, it } from "vitest";

import {
  APPLY_ACTION_EXPLANATION,
  DRAFT_UNAPPLIED_LABEL,
  FUZZY_RESOLUTION,
  FUZZY_SAMPLED_ANALYSIS_LABEL,
  FUZZY_SAMPLING_NOTICE,
  MATRIX_EDITOR_HISTORY_LIMIT,
  NAVIGATION_GROUPS,
  SAVE_ACTION_EXPLANATION,
  WORKSPACE_UNSAVED_LABEL,
  canRedo,
  canUndo,
  changeIndicators,
  createBoundedHistory,
  createTutorialState,
  fuzzyResolutionLabel,
  normalizeFuzzyResolution,
  recordHistory,
  redoHistory,
  reduceTutorialState,
  reduceWorkspaceChangeState,
  resolveSectionNavigation,
  resetHistory,
  sectionMetadata,
  synthesisCandidateCountLabel,
  synthesisOutcomeWording,
  tutorialCanSkip,
  undoHistory,
  workspaceDisplayName,
  type TutorialState,
  type WorkspaceChangeState,
} from "./phase6-state";

describe("grouped Phase 6 navigation", () => {
  it("keeps every section in the required conceptual hierarchy", () => {
    expect(NAVIGATION_GROUPS.map((group) => group.label)).toEqual([
      "EXPLORE",
      "ANALYZE",
      "BUILD",
      "FUZZY",
    ]);
    expect(
      NAVIGATION_GROUPS.map((group) => ({
        id: group.id,
        sections: group.sections.map((section) => section.label),
      })),
    ).toEqual([
      { id: "EXPLORE", sections: ["Workbench", "Truth Table", "Structure"] },
      { id: "ANALYZE", sections: ["Compare", "Logic Lab"] },
      { id: "BUILD", sections: ["Matrix Editor", "Synthesis"] },
      { id: "FUZZY", sections: ["Fuzzy Lab"] },
    ]);
  });

  it("marks only Workbench as the full formula workspace and separates fuzzy semantics", () => {
    expect(sectionMetadata("workbench").formulaWorkspace).toBe("full");
    expect(sectionMetadata("table").formulaWorkspace).toBe("context");
    expect(sectionMetadata("fuzzy")).toMatchObject({ group: "FUZZY", semantics: "fuzzy" });
  });

  it("keeps a Truth Table request when fuzzy semantics are active", () => {
    expect(resolveSectionNavigation("table", true)).toEqual({
      section: "table",
      switchToFiniteSemantics: true,
    });
    expect(resolveSectionNavigation("fuzzy", true)).toEqual({
      section: "fuzzy",
      switchToFiniteSemantics: false,
    });
    expect(resolveSectionNavigation("table", false)).toEqual({
      section: "table",
      switchToFiniteSemantics: false,
    });
  });
});

describe("bounded immutable draft history", () => {
  it("defaults to 100 snapshots and never mutates an older history value", () => {
    const initial = createBoundedHistory<Readonly<{ value: number }>>(
      Object.freeze({ value: 0 }),
    );
    const changed = recordHistory(initial, Object.freeze({ value: 1 }));

    expect(MATRIX_EDITOR_HISTORY_LIMIT).toBe(100);
    expect(initial).toEqual({ past: [], present: { value: 0 }, future: [], limit: 100 });
    expect(changed.past).toEqual([{ value: 0 }]);
    expect(changed.present).toEqual({ value: 1 });
    expect(canUndo(changed)).toBe(true);
    expect(canRedo(changed)).toBe(false);
  });

  it("bounds past snapshots and clears redo when a new edit branches", () => {
    let history = createBoundedHistory(0, 3);
    for (const value of [1, 2, 3, 4]) history = recordHistory(history, value);
    expect(history.past).toEqual([1, 2, 3]);

    const undone = undoHistory(history);
    expect(undone).toMatchObject({ past: [1, 2], present: 3, future: [4] });
    expect(canRedo(undone)).toBe(true);

    const branched = recordHistory(undone, 30);
    expect(branched).toMatchObject({ past: [1, 2, 3], present: 30, future: [] });
  });

  it("supports undo, redo, duplicate suppression and reset", () => {
    const initial = createBoundedHistory("a");
    const changed = recordHistory(initial, "b");
    expect(recordHistory(changed, "b")).toBe(changed);

    const undone = undoHistory(changed);
    expect(undone.present).toBe("a");
    expect(redoHistory(undone).present).toBe("b");
    expect(undoHistory(initial)).toBe(initial);
    expect(resetHistory(changed, "loaded")).toEqual({
      past: [],
      present: "loaded",
      future: [],
      limit: 100,
    });
  });
});

describe("optional four-step tutorial", () => {
  const token = Object.freeze({ workspaceRevision: "real-work-7" });

  function assertWorkspacePreserved(state: TutorialState<typeof token>): void {
    expect(state.workspaceToken).toBe(token);
  }

  it("offers Start or Skip on first run and Skip preserves the real workspace", () => {
    const offered = createTutorialState(token);
    expect(offered).toMatchObject({ phase: "first-run-offer", step: null });
    expect(tutorialCanSkip(offered)).toBe(true);

    const skipped = reduceTutorialState(offered, { type: "skip" });
    expect(skipped).toMatchObject({
      phase: "idle",
      step: null,
      preference: { firstRunOfferSeen: true },
    });
    assertWorkspacePreserved(skipped);
  });

  it("is skippable at every step, advances exactly four steps and remains reopenable", () => {
    let state = reduceTutorialState(createTutorialState(token), { type: "start" });
    for (const step of [1, 2, 3, 4] as const) {
      expect(state.step).toBe(step);
      expect(tutorialCanSkip(state)).toBe(true);
      assertWorkspacePreserved(reduceTutorialState(state, { type: "skip" }));
      if (step < 4) state = reduceTutorialState(state, { type: "next" });
    }

    const completed = reduceTutorialState(state, { type: "next" });
    expect(completed).toMatchObject({ phase: "idle", step: null });
    const reopened = reduceTutorialState(completed, { type: "reopen" });
    expect(reopened).toMatchObject({ phase: "running", step: 1, source: "manual" });
    assertWorkspacePreserved(reopened);
  });

  it("the automatic-presentation preference never disables manual reopening", () => {
    let state = createTutorialState(token);
    state = reduceTutorialState(state, { type: "setAutomaticPresentation", enabled: false });
    state = reduceTutorialState(state, { type: "skip" });

    const nextLaunch = createTutorialState(token, state.preference);
    expect(nextLaunch.phase).toBe("idle");
    expect(reduceTutorialState(nextLaunch, { type: "reopen" }).phase).toBe("running");
  });
});

describe("independent Apply and Save state", () => {
  const clean: WorkspaceChangeState = { workspaceDirty: false, draftUnapplied: false };

  it("a draft edit makes both independent indicators visible", () => {
    const changed = reduceWorkspaceChangeState(clean, { type: "draftChanged" });
    expect(changeIndicators(changed)).toEqual([
      { kind: "draft", label: DRAFT_UNAPPLIED_LABEL },
      { kind: "workspace", label: WORKSPACE_UNSAVED_LABEL },
    ]);
    expect(workspaceDisplayName("Experiment.tinylogic", changed)).toBe(
      "Experiment.tinylogic ●",
    );
  });

  it("Save preserves unapplied draft state while Apply preserves unsaved workspace state", () => {
    const changed = reduceWorkspaceChangeState(clean, { type: "draftChanged" });
    const saved = reduceWorkspaceChangeState(changed, { type: "workspaceSaved" });
    expect(saved).toEqual({ workspaceDirty: false, draftUnapplied: true });

    const applied = reduceWorkspaceChangeState(changed, { type: "draftApplied" });
    expect(applied).toEqual({ workspaceDirty: true, draftUnapplied: false });
    expect(APPLY_ACTION_EXPLANATION).not.toBe(SAVE_ACTION_EXPLANATION);
  });

  it("loads a saved workspace whose draft can still be newer than its active logic", () => {
    expect(
      reduceWorkspaceChangeState(
        { workspaceDirty: true, draftUnapplied: false },
        { type: "workspaceLoaded", draftUnapplied: true },
      ),
    ).toEqual({ workspaceDirty: false, draftUnapplied: true });
  });
});

describe("bounded fuzzy sampling language", () => {
  it("uses the specified defaults and clamps each axis to the practical hard bound", () => {
    expect(normalizeFuzzyResolution(Number.NaN, 1)).toBe(201);
    expect(normalizeFuzzyResolution(Number.NaN, 2)).toBe(101);
    expect(normalizeFuzzyResolution(1, 1)).toBe(FUZZY_RESOLUTION.minimum);
    expect(normalizeFuzzyResolution(9_999, 2)).toBe(FUZZY_RESOLUTION.maximum);
    expect(fuzzyResolutionLabel(101, 2)).toBe("Resolution: 101 × 101");
    expect(fuzzyResolutionLabel(201, 1)).toBe("Resolution: 201 samples");
  });

  it("carries the mandatory warning that sampling is not proof", () => {
    expect(FUZZY_SAMPLED_ANALYSIS_LABEL).toBe("Sampled analysis");
    expect(FUZZY_SAMPLING_NOTICE).toContain("numerical samples");
    expect(FUZZY_SAMPLING_NOTICE).toContain("not mathematical proof");
    expect(FUZZY_SAMPLING_NOTICE).toContain("[0,1]");
    expect(FUZZY_SAMPLING_NOTICE).not.toMatch(/proven valid/i);
  });
});

describe("mathematically precise synthesis outcomes", () => {
  it("distinguishes the four required outcomes", () => {
    expect(synthesisOutcomeWording("complete", 0)).toEqual({
      headline: "Search complete — no solutions",
      candidateSummary: null,
    });
    expect(synthesisOutcomeWording("workBudgetExhausted", 0).headline).toBe(
      "Search budget exhausted",
    );
    expect(synthesisOutcomeWording("cancelled", 0).headline).toBe("Search cancelled");
    expect(synthesisOutcomeWording("complete", 3).headline).toBe("3 candidates found");
  });

  it("does not erase candidates found before cancellation or budget exhaustion", () => {
    expect(synthesisOutcomeWording("workBudgetExhausted", 2)).toEqual({
      headline: "Search budget exhausted",
      candidateSummary: "2 candidates found",
    });
    expect(synthesisOutcomeWording("cancelled", 1)).toEqual({
      headline: "Search cancelled",
      candidateSummary: "1 candidate found",
    });
    expect(synthesisCandidateCountLabel(-3)).toBe("0 candidates found");
  });
});
