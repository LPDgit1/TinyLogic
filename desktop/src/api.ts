import { invoke } from "@tauri-apps/api/core";

import type { EditorOperator, EditorValueKey } from "./ui-state";
import type {
  AlgebraAnalysisDto,
  CommandErrorDto,
  CompareLogicsDto,
  EditorAddValueDto,
  EditorSnapshotDto,
  EquivalenceDto,
  EvaluationDto,
  EvaluationTraceDto,
  FileDialogKind,
  FileWriteDto,
  FormulaStructureDto,
  FuzzyAssignmentDto,
  FuzzyAuthoringDto,
  FuzzyCsvExportDto,
  FuzzyEvaluationDto,
  FuzzyFamilyDto,
  FuzzySampleDto,
  FuzzyTraceDto,
  LogicInspectionDto,
  LogicDiffDto,
  LogicSummaryDto,
  ParseFormulaDto,
  SeparatorOptionsDto,
  SeparatorResultDto,
  SynthesisCandidateDto,
  SynthesisEstimateDto,
  SynthesisJobDto,
  SynthesisRequestDto,
  SynthesisStartDto,
  PinnedCandidateSummaryDto,
  PortableEditorDto,
  TruthTablePageDto,
  TruthTableCsvExportDto,
  TruthTableCsvPlanDto,
  ValidityDto,
  WorkspaceAuthoringDto,
  WorkspaceDocumentDto,
} from "./types";

export function listLogics(): Promise<LogicSummaryDto[]> {
  return invoke("list_logics");
}

export function parseFormula(source: string): Promise<ParseFormulaDto> {
  return invoke("parse_formula", { source });
}

export function evaluateFormula(
  source: string,
  logicId: string,
  assignment: number[],
): Promise<EvaluationDto> {
  return invoke("evaluate_formula", { source, logicId, assignment });
}

export function evaluationTrace(
  source: string,
  logicId: string,
  assignment: number[],
): Promise<EvaluationTraceDto> {
  return invoke("evaluation_trace", { source, logicId, assignment });
}

export function validity(source: string, logicId: string): Promise<ValidityDto> {
  return invoke("validity", { source, logicId });
}

export function equivalence(
  leftSource: string,
  rightSource: string,
  logicId: string,
): Promise<EquivalenceDto> {
  return invoke("equivalence", { leftSource, rightSource, logicId });
}

export function truthTablePage(
  source: string,
  logicId: string,
  start: number,
  limit: number,
): Promise<TruthTablePageDto> {
  return invoke("truth_table_page", { source, logicId, start, limit });
}

export function formulaStructure(source: string): Promise<FormulaStructureDto> {
  return invoke("formula_structure", { source });
}

export function compareLogics(
  source: string,
  logicIds: string[],
): Promise<CompareLogicsDto> {
  return invoke("compare_logics", { source, logicIds });
}

export function logicDiff(
  firstLogicId: string,
  secondLogicId: string,
  mapping: number[] | null = null,
): Promise<LogicDiffDto> {
  return invoke("logic_diff", { firstLogicId, secondLogicId, mapping });
}

export function inspectLogic(logicId: string): Promise<LogicInspectionDto> {
  return invoke("inspect_logic", { logicId });
}

export function analyzeLogic(logicId: string): Promise<AlgebraAnalysisDto> {
  return invoke("analyze_logic", { logicId });
}

export function findSeparator(
  logicAId: string,
  logicBId: string,
  options: SeparatorOptionsDto,
): Promise<SeparatorResultDto> {
  return invoke("find_separator", { logicAId, logicBId, options });
}

export function editorNew(id: string, name: string): Promise<EditorSnapshotDto> {
  return invoke("editor_new", { id, name });
}

export function editorCloneBuiltin(logicId: string): Promise<EditorSnapshotDto> {
  return invoke("editor_clone_builtin", { logicId });
}

export function editorSetMetadata(
  id: string | null,
  name: string | null,
): Promise<EditorSnapshotDto> {
  return invoke("editor_set_metadata", { id, name });
}

export function editorAddValue(name: string): Promise<EditorAddValueDto> {
  return invoke("editor_add_value", { name });
}

export function editorRemoveValue(key: EditorValueKey): Promise<EditorSnapshotDto> {
  return invoke("editor_remove_value", { key });
}

export function editorRenameValue(
  key: EditorValueKey,
  name: string,
): Promise<EditorSnapshotDto> {
  return invoke("editor_rename_value", { key, name });
}

export function editorReorderValue(
  key: EditorValueKey,
  newPosition: number,
): Promise<EditorSnapshotDto> {
  return invoke("editor_reorder_value", { key, newPosition });
}

export function editorSetDesignated(
  key: EditorValueKey,
  designated: boolean,
): Promise<EditorSnapshotDto> {
  return invoke("editor_set_designated", { key, designated });
}

export function editorSetConstant(
  constant: "false" | "true",
  valueKey: EditorValueKey | null,
): Promise<EditorSnapshotDto> {
  return invoke("editor_set_constant", { constant, valueKey });
}

export function editorSetCell(
  operator: EditorOperator,
  row: EditorValueKey,
  column: EditorValueKey | null,
  output: EditorValueKey | null,
): Promise<EditorSnapshotDto> {
  return invoke("editor_set_cell", { operator, row, column, output });
}

export function editorSnapshot(): Promise<EditorSnapshotDto> {
  return invoke("editor_snapshot");
}

export function editorUseCustom(): Promise<EditorSnapshotDto> {
  return invoke("editor_use_custom");
}

export function editorRestoreSnapshot(snapshot: PortableEditorDto): Promise<EditorSnapshotDto> {
  return invoke("editor_restore_snapshot", { snapshot });
}

export function listFuzzyFamilies(): Promise<FuzzyFamilyDto[]> {
  return invoke("list_fuzzy_families");
}

export function evaluateFuzzyFormula(
  source: string,
  familyId: string,
  assignment: FuzzyAssignmentDto[],
): Promise<FuzzyEvaluationDto> {
  return invoke("evaluate_fuzzy_formula", { source, familyId, assignment });
}

export function fuzzyEvaluationTrace(
  source: string,
  familyId: string,
  assignment: FuzzyAssignmentDto[],
): Promise<FuzzyTraceDto> {
  return invoke("fuzzy_evaluation_trace", { source, familyId, assignment });
}

export function sampleFuzzyFormula(
  source: string,
  familyIds: string[],
  xVariable: string,
  yVariable: string | null,
  fixedAssignments: FuzzyAssignmentDto[],
  resolution: number,
): Promise<FuzzySampleDto[]> {
  return invoke("sample_fuzzy_formula", {
    source,
    familyIds,
    xVariable,
    yVariable,
    fixedAssignments,
    resolution,
  });
}

export function workspaceNew(): Promise<WorkspaceDocumentDto> {
  return invoke("workspace_new");
}

export function exitApplication(): Promise<void> {
  return invoke("exit_application");
}

export function workspaceSnapshot(): Promise<WorkspaceDocumentDto> {
  return invoke("workspace_snapshot");
}

export function workspaceOpen(path: string): Promise<WorkspaceDocumentDto> {
  return invoke("workspace_open", { path });
}

export function workspaceSave(authoring: WorkspaceAuthoringDto): Promise<FileWriteDto> {
  return invoke("workspace_save", { authoring });
}

export function workspaceSaveAs(
  path: string,
  authoring: WorkspaceAuthoringDto,
): Promise<FileWriteDto> {
  return invoke("workspace_save_as", { path, authoring });
}

export function portableLogicImport(path: string): Promise<EditorSnapshotDto> {
  return invoke("portable_logic_import", { path });
}

export function portableLogicExport(path: string): Promise<FileWriteDto> {
  return invoke("portable_logic_export", { path });
}

export function exportMarkdownReport(
  path: string,
  authoring: WorkspaceAuthoringDto,
): Promise<FileWriteDto> {
  return invoke("export_markdown_report", { path, authoring });
}

export function planTruthTableCsv(
  source: string,
  logicId: string,
  rowLimit: number,
): Promise<TruthTableCsvPlanDto> {
  return invoke("plan_truth_table_csv_export", { source, logicId, rowLimit });
}

export function exportTruthTableCsv(
  path: string,
  source: string,
  logicId: string,
  rowLimit: number,
): Promise<TruthTableCsvExportDto> {
  return invoke("export_truth_table_csv", { path, source, logicId, rowLimit });
}

export function exportFuzzySampleCsv(
  path: string,
  source: string,
  fuzzy: FuzzyAuthoringDto,
): Promise<FuzzyCsvExportDto> {
  return invoke("export_fuzzy_sample_csv", { path, source, fuzzy });
}

export function synthesisPinCandidate(
  jobId: number,
  index: number,
  label: string | null = null,
): Promise<PinnedCandidateSummaryDto[]> {
  return invoke("synthesis_pin_candidate", { jobId, index, label });
}

export function synthesisUnpinCandidate(
  candidateId: string,
): Promise<PinnedCandidateSummaryDto[]> {
  return invoke("synthesis_unpin_candidate", { candidateId });
}

export function pickOpenPath(kind: FileDialogKind): Promise<string | null> {
  return invoke("pick_open_path", { kind });
}

export function pickSavePath(
  kind: FileDialogKind,
  suggestedName: string,
): Promise<string | null> {
  return invoke("pick_save_path", { kind, suggestedName });
}

export function synthesisEstimate(request: SynthesisRequestDto): Promise<SynthesisEstimateDto> {
  return invoke("synthesis_estimate", { request });
}

export function synthesisStart(request: SynthesisRequestDto): Promise<SynthesisStartDto> {
  return invoke("synthesis_start", { request });
}

export function synthesisPoll(jobId: number): Promise<SynthesisJobDto> {
  return invoke("synthesis_poll", { jobId });
}

export function synthesisCancel(jobId: number): Promise<SynthesisJobDto> {
  return invoke("synthesis_cancel", { jobId });
}

export function synthesisCandidate(
  jobId: number,
  index: number,
): Promise<SynthesisCandidateDto> {
  return invoke("synthesis_candidate", { jobId, index });
}

export function synthesisCandidateToEditor(
  jobId: number,
  index: number,
): Promise<EditorSnapshotDto> {
  return invoke("synthesis_candidate_to_editor", { jobId, index });
}

export function commandError(error: unknown): CommandErrorDto {
  if (isCommandError(error)) {
    return error;
  }
  if (error instanceof Error) {
    return { code: "frontend", message: error.message };
  }
  return { code: "unknown", message: String(error) };
}

function isCommandError(value: unknown): value is CommandErrorDto {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    typeof value.code === "string" &&
    "message" in value &&
    typeof value.message === "string"
  );
}
