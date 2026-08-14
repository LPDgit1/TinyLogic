export const OPERATOR_INSERTS = {
  not: "!",
  and: " & ",
  or: " | ",
  implies: " -> ",
  iff: " <-> ",
} as const;

export type OperatorInsert = keyof typeof OPERATOR_INSERTS;

export const DERIVED_OPERATOR_EXPANSIONS = {
  nand: "!(a & b)",
  nor: "!(a | b)",
  xor: "!(a <-> b)",
  xnor: "a <-> b",
} as const;

export type DerivedOperatorInsert = keyof typeof DERIVED_OPERATOR_EXPANSIONS;

export interface SearchablePaletteCommand {
  id: string;
  label: string;
  keywords?: string;
  enabled: boolean;
}

export function filterPaletteCommands(
  commands: SearchablePaletteCommand[],
  query: string,
): string[] {
  const terms = query.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
  return commands
    .filter((command) => {
      const haystack = `${command.label} ${command.keywords ?? ""}`.toLocaleLowerCase();
      return terms.every((term) => haystack.includes(term));
    })
    .sort((left, right) => Number(right.enabled) - Number(left.enabled))
    .map((command) => command.id);
}

export interface TextInsertion {
  text: string;
  selectionStart: number;
  selectionEnd: number;
}

export function insertFormulaOperator(
  text: string,
  selectionStart: number,
  selectionEnd: number,
  operator: OperatorInsert,
): TextInsertion {
  const start = clampInteger(selectionStart, 0, text.length);
  const end = clampInteger(selectionEnd, start, text.length);
  const token = OPERATOR_INSERTS[operator];
  const nextText = `${text.slice(0, start)}${token}${text.slice(end)}`;
  const caret = start + token.length;
  return { text: nextText, selectionStart: caret, selectionEnd: caret };
}

export function insertDerivedFormulaOperator(
  text: string,
  selectionStart: number,
  selectionEnd: number,
  operator: DerivedOperatorInsert,
): TextInsertion {
  const start = clampInteger(selectionStart, 0, text.length);
  const end = clampInteger(selectionEnd, start, text.length);
  const selected = text.slice(start, end);
  const left = selected === "" ? "a" : selected;
  const primitive = DERIVED_OPERATOR_EXPANSIONS[operator].replace("a", left);
  // Parenthesize the complete expansion so insertion into a surrounding
  // expression cannot change its intended grouping.
  const inserted = `(${primitive})`;
  const nextText = `${text.slice(0, start)}${inserted}${text.slice(end)}`;
  const placeholderOffset = selected === "" ? inserted.indexOf("a") : inserted.lastIndexOf("b");
  const placeholderStart = start + placeholderOffset;
  return {
    text: nextText,
    selectionStart: placeholderStart,
    selectionEnd: placeholderStart + 1,
  };
}

export interface PageWindow {
  start: number;
  end: number;
  pageSize: number;
  totalRows: number;
}

export function pageWindow(
  totalRows: number,
  requestedStart: number,
  pageSize = 100,
): PageWindow {
  const total = Math.max(0, Math.trunc(totalRows));
  const size = Math.max(1, Math.trunc(pageSize));
  const maxStart = total === 0 ? 0 : total - 1;
  const start = clampInteger(requestedStart, 0, maxStart);
  return {
    start,
    end: Math.min(total, start + size),
    pageSize: size,
    totalRows: total,
  };
}

export function nextPageStart(window: PageWindow): number {
  return window.end >= window.totalRows ? window.start : window.end;
}

export function previousPageStart(window: PageWindow): number {
  return Math.max(0, window.start - window.pageSize);
}

export function witnessPageStart(rowIndex: number, pageSize = 100): number {
  const size = Math.max(1, Math.trunc(pageSize));
  const row = Math.max(0, Math.trunc(rowIndex));
  return Math.floor(row / size) * size;
}

export function examinedRowCount(totalRows: number, witnessRowIndex?: number): number {
  const total = Math.max(0, Math.trunc(totalRows));
  if (witnessRowIndex === undefined) return total;
  return Math.min(total, Math.max(0, Math.trunc(witnessRowIndex)) + 1);
}

export type ParseState =
  | { status: "idle" }
  | { status: "pending" }
  | { status: "valid"; variables: string[] }
  | { status: "error"; message: string; start?: number; end?: number };

export type EvaluationState =
  | { status: "idle" }
  | { status: "pending" }
  | { status: "ready"; rawValue: string; designated: boolean }
  | { status: "error"; message: string };

export interface CommandState {
  selectedLogicId: string;
  parse: ParseState;
  evaluation: EvaluationState;
}

export type CommandEvent =
  | { type: "formulaChanged" }
  | { type: "parseStarted" }
  | { type: "parseSucceeded"; variables: string[] }
  | { type: "parseFailed"; message: string; start?: number; end?: number }
  | { type: "logicSelected"; logicId: string }
  | { type: "evaluationStarted" }
  | { type: "evaluationSucceeded"; rawValue: string; designated: boolean }
  | { type: "evaluationFailed"; message: string };

export function reduceCommandState(state: CommandState, event: CommandEvent): CommandState {
  switch (event.type) {
    case "formulaChanged":
    case "parseStarted":
      return { ...state, parse: { status: "pending" }, evaluation: { status: "idle" } };
    case "parseSucceeded":
      return {
        ...state,
        parse: { status: "valid", variables: [...event.variables] },
        evaluation: { status: "idle" },
      };
    case "parseFailed":
      return {
        ...state,
        parse: {
          status: "error",
          message: event.message,
          ...(event.start === undefined ? {} : { start: event.start }),
          ...(event.end === undefined ? {} : { end: event.end }),
        },
        evaluation: { status: "idle" },
      };
    case "logicSelected":
      return {
        ...state,
        selectedLogicId: event.logicId,
        evaluation: { status: "idle" },
      };
    case "evaluationStarted":
      return { ...state, evaluation: { status: "pending" } };
    case "evaluationSucceeded":
      return {
        ...state,
        evaluation: {
          status: "ready",
          rawValue: event.rawValue,
          designated: event.designated,
        },
      };
    case "evaluationFailed":
      return {
        ...state,
        evaluation: { status: "error", message: event.message },
      };
  }
}

export type EditorOperator = "not" | "and" | "or" | "implies" | "iff";
export type EditorValueKey = number;
export type EditorCoordinateSpace = "editorKey" | "denseIndex";

export interface EditorCellLocation {
  operator: EditorOperator;
  row: EditorValueKey;
  column: EditorValueKey | null;
}

export interface EditorMatrixCoordinate {
  coordinateSpace: EditorCoordinateSpace;
  operator: EditorOperator;
  row: EditorValueKey;
  column?: EditorValueKey;
}

export interface EditorCellAction {
  operator: EditorOperator;
  rowKey: EditorValueKey;
  columnKey: EditorValueKey | null;
  resultKey: EditorValueKey | null;
}

export function editorCellAction(
  operator: EditorOperator,
  rowKey: EditorValueKey,
  columnKey: EditorValueKey | null,
  resultKey: EditorValueKey | null,
): EditorCellAction {
  return { operator, rowKey, columnKey, resultKey };
}

export function editorCellKey(
  operator: EditorOperator,
  rowKey: EditorValueKey,
  columnKey: EditorValueKey | null,
): string {
  return `${operator}:${rowKey}:${columnKey === null ? "unary" : columnKey}`;
}

export function highlightedEditorCell(location: EditorCellLocation | null): string | null {
  return location === null
    ? null
    : editorCellKey(location.operator, location.row, location.column);
}

export function highlightedEditorCoordinate(
  location: EditorMatrixCoordinate | null | undefined,
): string | null {
  return location === null ||
    location === undefined ||
    location.coordinateSpace !== "editorKey"
    ? null
    : editorCellKey(location.operator, location.row, location.column ?? null);
}

export interface EditorFlowState {
  revision: number;
  valid: boolean;
  highlightedCell: string | null;
  customLogicId: string | null;
}

export type EditorFlowEvent =
  | { type: "snapshot"; valid: boolean; invalidCell: EditorCellLocation | null }
  | { type: "customLogicActivated"; logicId: string };

export function reduceEditorFlow(
  state: EditorFlowState,
  event: EditorFlowEvent,
): EditorFlowState {
  if (event.type === "customLogicActivated") {
    return { ...state, customLogicId: event.logicId };
  }
  return {
    ...state,
    revision: state.revision + 1,
    valid: event.valid,
    highlightedCell: highlightedEditorCell(event.invalidCell),
    ...(event.valid ? {} : { customLogicId: null }),
  };
}

function clampInteger(value: number, minimum: number, maximum: number): number {
  const integer = Number.isFinite(value) ? Math.trunc(value) : minimum;
  return Math.min(maximum, Math.max(minimum, integer));
}
