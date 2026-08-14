import { describe, expect, it } from "vitest";

import {
  editorCellAction,
  editorCellKey,
  examinedRowCount,
  filterPaletteCommands,
  highlightedEditorCoordinate,
  insertDerivedFormulaOperator,
  insertFormulaOperator,
  nextPageStart,
  pageWindow,
  previousPageStart,
  reduceCommandState,
  reduceEditorFlow,
  witnessPageStart,
  type CommandState,
  type EditorFlowState,
} from "./ui-state";
import { LABORATORY_EXAMPLES } from "./examples";

describe("formula operator insertion", () => {
  it("inserts ASCII syntax at the active selection", () => {
    expect(insertFormulaOperator("pq", 1, 1, "and")).toEqual({
      text: "p & q",
      selectionStart: 4,
      selectionEnd: 4,
    });
    expect(insertFormulaOperator("p q", 1, 2, "implies")).toEqual({
      text: "p -> q",
      selectionStart: 5,
      selectionEnd: 5,
    });
    expect(insertFormulaOperator("p", 0, 0, "not")).toEqual({
      text: "!p",
      selectionStart: 1,
      selectionEnd: 1,
    });
  });

  it("inserts visible derived macros as primitive ASCII formulas", () => {
    expect(insertDerivedFormulaOperator("", 0, 0, "nand")).toEqual({
      text: "(!(a & b))",
      selectionStart: 3,
      selectionEnd: 4,
    });
    expect(insertDerivedFormulaOperator("p", 0, 1, "xor")).toEqual({
      text: "(!(p <-> b))",
      selectionStart: 9,
      selectionEnd: 10,
    });
    expect(insertDerivedFormulaOperator("", 0, 0, "xnor").text).toBe("(a <-> b)");
  });
});

describe("truth-table pagination", () => {
  it("preserves direct high offsets and computes bounded windows", () => {
    expect(pageWindow(33_554_432, 32_000_123, 100)).toEqual({
      start: 32_000_123,
      end: 32_000_223,
      pageSize: 100,
      totalRows: 33_554_432,
    });
  });

  it("navigates pages and places witnesses on their containing page", () => {
    const page = pageWindow(1_024, 500, 100);
    expect(previousPageStart(page)).toBe(400);
    expect(nextPageStart(page)).toBe(600);
    expect(witnessPageStart(1_023, 100)).toBe(1_000);
    expect(pageWindow(1_024, witnessPageStart(1_023), 100).end).toBe(1_024);
  });

  it("distinguishes the total assignment space from early witness termination", () => {
    expect(examinedRowCount(1_024)).toBe(1_024);
    expect(examinedRowCount(1_024, 0)).toBe(1);
    expect(examinedRowCount(1_024, 23)).toBe(24);
  });
});

describe("command presentation state", () => {
  const initial: CommandState = {
    selectedLogicId: "classical",
    parse: { status: "idle" },
    evaluation: { status: "idle" },
  };

  it("retains positioned parse errors and clears stale evaluation", () => {
    const ready = reduceCommandState(initial, {
      type: "evaluationSucceeded",
      rawValue: "T",
      designated: true,
    });
    const failed = reduceCommandState(ready, {
      type: "parseFailed",
      message: "expected expression",
      start: 4,
      end: 6,
    });
    expect(failed.parse).toEqual({
      status: "error",
      message: "expected expression",
      start: 4,
      end: 6,
    });
    expect(failed.evaluation).toEqual({ status: "idle" });
  });

  it("clears evaluation on logic selection and records evaluation results", () => {
    const selected = reduceCommandState(initial, {
      type: "logicSelected",
      logicId: "k3",
    });
    expect(selected.selectedLogicId).toBe("k3");
    expect(selected.evaluation.status).toBe("idle");
    expect(
      reduceCommandState(selected, {
        type: "evaluationSucceeded",
        rawValue: "U",
        designated: false,
      }).evaluation,
    ).toEqual({ status: "ready", rawValue: "U", designated: false });
  });
});

describe("command palette and bundled examples", () => {
  it("filters deterministically across labels and keywords and keeps disabled matches visible", () => {
    const commands = [
      { id: "trace", label: "Explain current result", keywords: "evaluation trace", enabled: true },
      { id: "logic", label: "Analyze current logic", keywords: "properties", enabled: false },
      { id: "table", label: "Open truth table", enabled: true },
    ];
    expect(filterPaletteCommands(commands, "trace")).toEqual(["trace"]);
    expect(filterPaletteCommands(commands, "current logic")).toEqual(["logic"]);
    expect(filterPaletteCommands(commands, "")).toEqual(["trace", "table", "logic"]);
  });

  it("bundles every required interactive Phase 5 example", () => {
    expect(LABORATORY_EXAMPLES.map((example) => example.id)).toEqual([
      "classical-excluded-middle",
      "classical-modus-ponens",
      "k3-excluded-middle",
      "lp-paraconsistency",
      "l3-implication",
      "k3-lp-separator",
      "evaluation-trace",
      "clone-k3",
      "break-associativity",
      "synthesize-classical-and",
    ]);
  });
});

describe("stable-key matrix editor state", () => {
  it("uses stable keys in every cell action payload", () => {
    expect(editorCellAction("implies", 41, 7, 99)).toEqual({
      operator: "implies",
      rowKey: 41,
      columnKey: 7,
      resultKey: 99,
    });
    expect(editorCellAction("not", 41, null, null)).toEqual({
      operator: "not",
      rowKey: 41,
      columnKey: null,
      resultKey: null,
    });
  });

  it("maps validation coordinates to one exact highlighted cell", () => {
    const initial: EditorFlowState = {
      revision: 0,
      valid: true,
      highlightedCell: null,
      customLogicId: null,
    };
    const invalid = reduceEditorFlow(initial, {
      type: "snapshot",
      valid: false,
      invalidCell: { operator: "and", row: 41, column: 7 },
    });
    expect(invalid.highlightedCell).toBe(editorCellKey("and", 41, 7));
    expect(invalid.valid).toBe(false);
    expect(
      highlightedEditorCoordinate({
        coordinateSpace: "editorKey",
        operator: "and",
        row: 41,
        column: 7,
      }),
    ).toBe(editorCellKey("and", 41, 7));
    expect(
      highlightedEditorCoordinate({
        coordinateSpace: "denseIndex",
        operator: "and",
        row: 1,
        column: 0,
      }),
    ).toBeNull();
  });

  it("records the custom logic flow only after activation", () => {
    const initial: EditorFlowState = {
      revision: 2,
      valid: true,
      highlightedCell: null,
      customLogicId: null,
    };
    const activated = reduceEditorFlow(initial, {
      type: "customLogicActivated",
      logicId: "custom-lab",
    });
    expect(activated.customLogicId).toBe("custom-lab");
    expect(activated.revision).toBe(2);
  });
});
