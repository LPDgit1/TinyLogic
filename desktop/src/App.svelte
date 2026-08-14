<script lang="ts">
  import { onMount, tick } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  import {
    analyzeLogic,
    commandError,
    compareLogics,
    editorAddValue,
    editorCloneBuiltin,
    editorNew,
    editorRemoveValue,
    editorRenameValue,
    editorReorderValue,
    editorSetCell,
    editorSetConstant,
    editorSetDesignated,
    editorSetMetadata,
    editorSnapshot,
    editorRestoreSnapshot,
    editorUseCustom,
    equivalence,
    exitApplication,
    evaluateFormula,
    evaluationTrace,
    evaluateFuzzyFormula,
    exportFuzzySampleCsv,
    exportMarkdownReport,
    exportTruthTableCsv,
    findSeparator,
    formulaStructure,
    inspectLogic,
    listFuzzyFamilies,
    listLogics,
    logicDiff,
    parseFormula,
    pickOpenPath,
    pickSavePath,
    planTruthTableCsv,
    portableLogicExport,
    portableLogicImport,
    fuzzyEvaluationTrace,
    sampleFuzzyFormula,
    synthesisCancel,
    synthesisCandidate,
    synthesisCandidateToEditor,
    synthesisEstimate,
    synthesisPoll,
    synthesisPinCandidate,
    synthesisStart,
    truthTablePage,
    validity,
    workspaceNew,
    workspaceOpen,
    workspaceSave,
    workspaceSaveAs,
    workspaceSnapshot,
  } from "./api";
  import AlgebraPanel from "./components/AlgebraPanel.svelte";
  import CommandPalette from "./components/CommandPalette.svelte";
  import ConfirmationDialog from "./components/ConfirmationDialog.svelte";
  import EvaluationTraceView from "./components/EvaluationTraceView.svelte";
  import ExamplesGallery from "./components/ExamplesGallery.svelte";
  import FileActions from "./components/FileActions.svelte";
  import FuzzyLab, {
    type FuzzySampleRequest,
    type FuzzySampleResponse,
  } from "./components/FuzzyLab.svelte";
  import FuzzyWorkbench from "./components/FuzzyWorkbench.svelte";
  import GraphView from "./components/GraphView.svelte";
  import HelpDrawer from "./components/HelpDrawer.svelte";
  import MatrixEditor from "./components/MatrixEditor.svelte";
  import LogicDiffView from "./components/LogicDiffView.svelte";
  import Navigation from "./components/Navigation.svelte";
  import QuickStartTutorial, {
    type TutorialEvidence,
  } from "./components/QuickStartTutorial.svelte";
  import SemanticsSelect from "./components/SemanticsSelect.svelte";
  import SynthesisPanel from "./components/SynthesisPanel.svelte";
  import UnsavedChangesDialog from "./components/UnsavedChangesDialog.svelte";
  import WitnessView from "./components/WitnessView.svelte";
  import { LABORATORY_EXAMPLES, type LaboratoryExampleId } from "./examples";
  import { presentParseError } from "./parse-ux";
  import {
    createTutorialState,
    canRedo,
    canUndo,
    createBoundedHistory,
    recordHistory,
    redoHistory,
    reduceTutorialState,
    reduceWorkspaceChangeState,
    resetHistory,
    resolveSectionNavigation,
    undoHistory,
    type BoundedHistory,
    type SectionId,
    type TutorialEvent,
    type TutorialPreference,
    type WorkspaceChangeState,
  } from "./phase6-state";
  import {
    beginFileOperation,
    completeFileOperation,
    completeLifecycleSave,
    completeWorkspaceAction,
    createWorkspaceLifecycleState,
    decideUnsavedChanges,
    lifecycleBusy,
    markWorkspaceAuthoringDirty,
    markWorkspaceSaved,
    requestWorkspaceAction as reduceWorkspaceAction,
    type FileOperationKind,
    type LifecycleEffect,
    type OperationOutcome,
    type WorkspaceAction,
    type WorkspaceLifecycleState,
  } from "./workspace-lifecycle";
  import {
    examinedRowCount,
    DERIVED_OPERATOR_EXPANSIONS,
    insertDerivedFormulaOperator,
    insertFormulaOperator,
    nextPageStart,
    pageWindow,
    previousPageStart,
    witnessPageStart,
    type EditorOperator,
    type EditorValueKey,
    type DerivedOperatorInsert,
    type OperatorInsert,
  } from "./ui-state";
  import type {
    AlgebraAnalysisDto,
    AssignmentValueDto,
    CommandErrorDto,
    CompareLogicsDto,
    EditorSnapshotDto,
    EquivalenceDto,
    EvaluationDto,
    EvaluationTraceDto,
    FormulaStructureDto,
    FuzzyEvaluationDto,
    FuzzyFamilyDto,
    FuzzyTraceDto,
    LogicInspectionDto,
    LogicDiffDto,
    LogicSummaryDto,
    MatrixCoordinateDto,
    ParseFormulaDto,
    SeparatorResultDto,
    SynthesisCandidateDto,
    SynthesisEstimateDto,
    SynthesisJobDto,
    SynthesisRequestDto,
    PinnedCandidateDto,
    PinnedCandidateSummaryDto,
    PortableEditorDto,
    TruthTablePageDto,
    TruthTableCsvPlanDto,
    TruthTableRowDto,
    ValidityDto,
    WorkspaceAuthoringDto,
    WorkspaceDocumentDto,
  } from "./types";

  type TabId = SectionId;
  const pageSize = 100;
  const tutorialPreferenceKey = "tinylogic.quickStart.preference.v1";

  function defaultSynthesisRequest(): SynthesisRequestDto {
    return {
      operator: "and",
      commutative: true,
      associative: true,
      idempotent: false,
      involutive: false,
      twoSidedIdentity: null,
      twoSidedAbsorber: null,
      requiredFixedPoints: [],
      forbiddenFixedPoints: [],
      andDistributesOverOr: false,
      orDistributesOverAnd: false,
      absorption: false,
      deMorganAnd: false,
      deMorganOr: false,
      excludedMiddle: false,
      nonContradiction: false,
      modusPonens: false,
      contraposition: false,
      explosion: false,
      maxSearchNodes: 100_000,
      maxSemanticRows: 2_000_000,
      maxStoredCandidates: 64,
      maxNaivePossibilities: 10_000_000,
    };
  }

  let formulaInput: HTMLTextAreaElement;
  let helpButton: HTMLButtonElement;
  let formula = "";
  let selectedLogicId = "classical";
  let selectedSemantics = "classical";
  let activeTab: TabId = "workbench";
  let logics: LogicSummaryDto[] = [];
  let fuzzyFamilies: FuzzyFamilyDto[] = [];
  let parseResult: ParseFormulaDto | null = null;
  let parseError: CommandErrorDto | null = null;
  let parsePending = false;
  let parseTimer: ReturnType<typeof setTimeout> | null = null;
  let parseRevision = 0;
  let assignments: Record<string, number> = {};
  let evaluationResult: EvaluationDto | null = null;
  let evaluationError: string | null = null;
  let evaluationPending = false;
  let evaluationRevision = 0;
  let fuzzyAssignments: Record<string, number> = {};
  let fuzzyEvaluationResult: FuzzyEvaluationDto | null = null;
  let fuzzyTraceResult: FuzzyTraceDto | null = null;
  let fuzzySamples: FuzzySampleResponse[] = [];
  let fuzzyLastRequest: FuzzySampleRequest | null = null;
  let fuzzyBusy = false;
  let fuzzyError: string | null = null;
  let evaluationTraceResult: EvaluationTraceDto | null = null;
  let tracePending = false;
  let traceError: string | null = null;
  let derivedExpansion: string | null = null;
  let advancedMode = false;
  let validityResult: ValidityDto | null = null;
  let validityPending = false;
  let validityError: string | null = null;
  let rightFormula = "p";
  let equivalenceResult: EquivalenceDto | null = null;
  let equivalencePending = false;
  let equivalenceError: string | null = null;

  let tablePage: TruthTablePageDto | null = null;
  let tablePending = false;
  let tableError: string | null = null;
  let tableStartInput = "0";
  let highlightedTableRow: number | null = null;

  let structure: FormulaStructureDto | null = null;
  let structurePending = false;
  let structureError: string | null = null;

  let comparisonIds: string[] = ["classical", "k3", "lp", "l3"];
  let compareMode: "across" | "diff" | "separator" = "across";
  let comparison: CompareLogicsDto | null = null;
  let comparisonPending = false;
  let comparisonError: string | null = null;
  let separatorLogicA = "k3";
  let separatorLogicB = "lp";
  let separatorVariableCount = 1;
  let separatorMaxSize = 5;
  let separatorBudget = 10_000;
  let separatorSemanticBudget = 2_000_000;
  let separatorResult: SeparatorResultDto | null = null;
  let separatorPending = false;
  let separatorError: string | null = null;
  let diffLogicA = "k3";
  let diffLogicB = "lp";
  let logicDiffResult: LogicDiffDto | null = null;
  let logicDiffPending = false;
  let logicDiffError: string | null = null;

  let inspection: LogicInspectionDto | null = null;
  let algebra: AlgebraAnalysisDto | null = null;
  let logicLabPending = false;
  let logicLabError: string | null = null;
  let inspectionOperator: EditorOperator = "and";
  let inspectionFocusCells: MatrixCoordinateDto[] = [];

  let editor: EditorSnapshotDto | null = null;
  let editorHistory: BoundedHistory<PortableEditorDto> | null = null;
  let editorBusy = false;
  let editorError: string | null = null;
  let globalError: string | null = null;
  let editorFocus: MatrixCoordinateDto | null = null;
  let synthesisEstimateResult: SynthesisEstimateDto | null = null;
  let synthesisJob: SynthesisJobDto | null = null;
  let synthesisCandidateResult: SynthesisCandidateDto | null = null;
  let synthesisBusy = false;
  let synthesisError: string | null = null;
  let synthesisJobId: number | null = null;
  let synthesisCandidateRevision = 0;
  let synthesisPollTimer: ReturnType<typeof setTimeout> | null = null;
  let synthesisOperator: EditorOperator = "and";
  let synthesisRequestState = defaultSynthesisRequest();
  let synthesisUnknownCells: MatrixCoordinateDto[] = [];
  let synthesizedEditorCells: MatrixCoordinateDto[] = [];
  let commandPaletteOpen = false;
  let examplesGalleryOpen = false;
  let helpOpen = false;
  let tutorialState = createTutorialState("workspace-0", {
    automaticallyPresent: false,
    firstRunOfferSeen: true,
  });
  let tutorialEvidence: TutorialEvidence = {
    pending: false,
    error: null,
    canonical: null,
    counterexample: null,
    traceLines: [],
    matrixCell: null,
  };
  let workspacePath: string | null = null;
  let workspaceChange: WorkspaceChangeState = {
    workspaceDirty: false,
    draftUnapplied: false,
  };
  let pinnedCandidates: PinnedCandidateDto[] = [];
  let pinnedCandidateSummaries: PinnedCandidateSummaryDto[] = [];
  let workspaceLifecycle = createWorkspaceLifecycleState();
  let fileBusy = false;
  let fileStatus: string | null = null;
  let suppressDirty = true;
  let unsavedDialogOpen = false;
  let pendingWorkspaceAction: WorkspaceAction | null = null;
  let pendingTruthTableExport: TruthTableCsvPlanDto | null = null;

  $: fuzzySelected = selectedSemantics.startsWith("fuzzy:");
  $: selectedFuzzyFamilyId = fuzzySelected
    ? selectedSemantics.slice("fuzzy:".length)
    : fuzzyLastRequest === null
      ? "zadeh-kd"
      : fuzzyLastRequest.familyIds[0] ?? "zadeh-kd";
  $: currentFuzzyFamily =
    fuzzyFamilies.find((family) => family.id === selectedFuzzyFamilyId) ?? null;
  $: workspaceName = workspacePath === null
    ? "Untitled.tinylogic"
    : workspacePath.split(/[\\/]/).at(-1) ?? "Untitled.tinylogic";

  $: currentLogic = logics.find((logic) => logic.selectionId === selectedLogicId) ?? null;
  $: fileBusy = lifecycleBusy(workspaceLifecycle);
  $: unsavedDialogOpen = workspaceLifecycle.status === "confirming";
  $: pendingWorkspaceAction = workspaceLifecycle.pendingAction;
  $: canQuery = parseResult !== null && parseError === null && !parsePending;
  $: parsePresentation =
    parseError === null
      ? null
      : presentParseError(formula, parseError.message, parseError.span);

  onMount(() => {
    void initialize();
    let unlistenClose: (() => void) | null = null;
    void getCurrentWindow()
      .onCloseRequested((event) => {
        event.preventDefault();
        requestWorkspaceAction("close");
      })
      .then((unlisten) => (unlistenClose = unlisten))
      .catch(() => {
        // Static browser previews have no native window; production Tauri does.
      });
    return () => {
      if (parseTimer !== null) clearTimeout(parseTimer);
      if (synthesisPollTimer !== null) clearTimeout(synthesisPollTimer);
      unlistenClose?.();
    };
  });

  async function initialize(): Promise<void> {
    try {
      tutorialState = createTutorialState("workspace-0", readTutorialPreference());
      const [availableLogics, availableFuzzyFamilies, document] = await Promise.all([
        listLogics(),
        listFuzzyFamilies(),
        workspaceSnapshot(),
      ]);
      logics = availableLogics;
      fuzzyFamilies = availableFuzzyFamilies;
      if (!logics.some((logic) => logic.selectionId === selectedLogicId)) {
        selectedLogicId = logics[0]?.selectionId ?? "classical";
      }
      await applyWorkspaceDocument(document);
      setWorkspaceLifecycle(createWorkspaceLifecycleState(false));
      suppressDirty = false;
    } catch (error) {
      globalError = commandError(error).message;
      suppressDirty = false;
    }
  }

  function markPersistableChanged(): void {
    if (!suppressDirty) {
      workspaceChange = reduceWorkspaceChangeState(workspaceChange, {
        type: "persistableChanged",
      });
      setWorkspaceLifecycle(markWorkspaceAuthoringDirty(workspaceLifecycle));
    }
  }

  function markDraftChanged(): void {
    if (!suppressDirty) {
      workspaceChange = reduceWorkspaceChangeState(workspaceChange, { type: "draftChanged" });
      setWorkspaceLifecycle(markWorkspaceAuthoringDirty(workspaceLifecycle));
    }
  }

  function markDraftApplied(): void {
    if (!suppressDirty) {
      workspaceChange = reduceWorkspaceChangeState(workspaceChange, { type: "draftApplied" });
      setWorkspaceLifecycle(markWorkspaceAuthoringDirty(workspaceLifecycle));
    }
  }

  function setWorkspaceLifecycle(state: WorkspaceLifecycleState): void {
    workspaceLifecycle = state;
    workspaceChange = { ...workspaceChange, workspaceDirty: state.dirty };
  }

  function portableEditor(snapshot: EditorSnapshotDto): PortableEditorDto {
    return {
      id: snapshot.id,
      name: snapshot.name,
      values: snapshot.values.map((value) => ({ ...value })),
      nextValueKey: snapshot.nextValueKey,
      falseValue: snapshot.falseValue,
      trueValue: snapshot.trueValue,
      matrices: {
        not: snapshot.matrices.not.map((cell) => ({ ...cell })),
        and: snapshot.matrices.and.map((cell) => ({ ...cell })),
        or: snapshot.matrices.or.map((cell) => ({ ...cell })),
        implies: snapshot.matrices.implies.map((cell) => ({ ...cell })),
        iff: snapshot.matrices.iff.map((cell) => ({ ...cell })),
      },
    };
  }

  function samePortableEditor(left: PortableEditorDto, right: PortableEditorDto): boolean {
    return JSON.stringify(left) === JSON.stringify(right);
  }

  function recordEditorHistory(snapshot: EditorSnapshotDto): void {
    const portable = portableEditor(snapshot);
    editorHistory = editorHistory === null
      ? createBoundedHistory(portable)
      : recordHistory(editorHistory, portable, samePortableEditor);
  }

  async function applyWorkspaceDocument(document: WorkspaceDocumentDto): Promise<void> {
    const previousSuppression = suppressDirty;
    suppressDirty = true;
    try {
      logics = await listLogics();
      workspacePath = document.path ?? null;
      formula = document.authoring.primaryFormula;
      rightFormula = document.authoring.comparisonFormula;
      const savedSemantics = document.authoring.selectedSemantics;
      if (savedSemantics.startsWith("fuzzy:")) {
        selectedSemantics = savedSemantics;
      } else if (fuzzyFamilies.some((family) => family.id === savedSemantics)) {
        selectedSemantics = `fuzzy:${savedSemantics}`;
      } else {
        selectedLogicId = logics.some((logic) => logic.selectionId === savedSemantics)
          ? savedSemantics
          : logics[0]?.selectionId ?? "boolean";
        selectedSemantics = selectedLogicId;
      }
      assignments = Object.fromEntries(
        document.authoring.assignments.map((entry) => [entry.variable, entry.value]),
      );
      fuzzyAssignments = Object.fromEntries(
        document.authoring.fuzzy.assignments.map((entry) => [entry.variable, entry.value]),
      );
      if (selectedSemantics.startsWith("fuzzy:")) {
        selectedSemantics = `fuzzy:${document.authoring.fuzzy.familyId}`;
      }
      const savedSection = document.authoring.orientation.majorSection as SectionId;
      activeTab = [
        "workbench",
        "table",
        "structure",
        "compare",
        "logic",
        "editor",
        "synthesis",
        "fuzzy",
      ].includes(savedSection)
        ? savedSection
        : "workbench";
      advancedMode = document.authoring.orientation.advancedMode;
      const savedOperator = document.authoring.orientation.matrixOperator as EditorOperator;
      inspectionOperator = ["not", "and", "or", "implies", "iff"].includes(savedOperator)
        ? savedOperator
        : "and";
      synthesisRequestState = document.authoring.synthesis.request;
      synthesisOperator = synthesisRequestState.operator;
      pinnedCandidates = document.authoring.pinnedCandidates;
      pinnedCandidateSummaries = document.pinnedCandidates;
      editor = document.editor;
      editorHistory = createBoundedHistory(portableEditor(document.editor));
      const sample = document.authoring.fuzzy.sample;
      fuzzyLastRequest = sample.varyingVariables.length === 0
        ? null
        : {
            target: { kind: "formula", formula },
            familyIds: [document.authoring.fuzzy.familyId],
            xVariable: sample.varyingVariables[0] ?? "",
            yVariable: sample.varyingVariables[1] ?? null,
            fixedAssignments: Object.fromEntries(
              sample.fixedAssignments.map((entry) => [entry.variable, entry.value]),
            ),
            resolution: sample.resolutionX,
          };
      fuzzySamples = [];
      clearFormulaResults();
      await runParse();
      if (
        fuzzyLastRequest !== null &&
        selectedSemantics.startsWith("fuzzy:") &&
        parseResult !== null
      ) {
        await requestFuzzySamples(fuzzyLastRequest);
      }
      workspaceChange = {
        ...workspaceChange,
        draftUnapplied: document.editor.applyState === "unappliedChanges",
      };
      fileStatus = workspacePath === null ? "New local workspace" : `Loaded ${workspaceName}`;
    } finally {
      suppressDirty = previousSuppression;
    }
  }

  function workspaceAuthoring(): WorkspaceAuthoringDto {
    const fuzzyRequest = fuzzyLastRequest;
    const persistentFuzzyRequest =
      fuzzyRequest?.target.kind === "formula" ? fuzzyRequest : null;
    return {
      primaryFormula: formula,
      comparisonFormula: rightFormula,
      selectedSemantics,
      assignments: Object.entries(assignments).map(([variable, value]) => ({ variable, value })),
      orientation: {
        majorSection: activeTab,
        workbenchTool: fuzzySelected ? "fuzzy-evaluate" : "evaluate",
        matrixOperator: inspectionOperator,
        advancedMode,
      },
      synthesis: {
        request: synthesisRequestState,
        selectedBase: null,
      },
      pinnedCandidates,
      fuzzy: {
        familyId: selectedFuzzyFamilyId,
        assignments: Object.entries(fuzzyAssignments).map(([variable, value]) => ({
          variable,
          value,
        })),
        sample: {
          varyingVariables:
            persistentFuzzyRequest === null
              ? []
              : [persistentFuzzyRequest.xVariable, persistentFuzzyRequest.yVariable].filter(
                  (value): value is string => value !== null && value !== "",
                ),
          fixedAssignments:
            persistentFuzzyRequest === null
              ? []
              : Object.entries(persistentFuzzyRequest.fixedAssignments).map(
                  ([variable, value]) => ({ variable, value }),
                ),
          resolutionX: persistentFuzzyRequest?.resolution ?? 101,
          resolutionY:
            persistentFuzzyRequest?.yVariable === null || persistentFuzzyRequest === null
            ? null
            : persistentFuzzyRequest.resolution,
        },
      },
    };
  }

  async function chooseSemantics(value: string): Promise<void> {
    if (value === selectedSemantics) return;
    selectedSemantics = value;
    if (!value.startsWith("fuzzy:")) selectedLogicId = value;
    await tick();
    evaluationRevision += 1;
    clearFormulaResults();
    fuzzyTraceResult = null;
    fuzzyError = null;
    markPersistableChanged();
    if (fuzzySelected && activeTab === "table") activeTab = "fuzzy";
    if (parseResult !== null) {
      if (fuzzySelected) syncFuzzyAssignments(parseResult.variables);
      else {
        assignments = Object.fromEntries(
          parseResult.variables.map((variable) => [
            variable,
            normalizedAssignment(assignments[variable]),
          ]),
        );
      }
      await runEvaluation();
      if (!fuzzySelected && activeTab === "table") await loadTable(0);
    }
    if (!fuzzySelected && activeTab === "logic") await loadLogicLab();
  }

  async function selectFiniteSemantics(logicId: string): Promise<void> {
    selectedLogicId = logicId;
    selectedSemantics = logicId;
    // Callers may immediately enter a finite-only view. Let the derived
    // fuzzySelected state settle before any guarded table/query operation.
    await tick();
  }

  async function saveWorkspaceBody(forceSaveAs = false): Promise<OperationOutcome> {
    globalError = null;
    try {
      let result;
      if (forceSaveAs || workspacePath === null) {
        const path = await pickSavePath("workspace", workspaceName);
        if (path === null) return "cancelled";
        result = await workspaceSaveAs(path, workspaceAuthoring());
      } else {
        result = await workspaceSave(workspaceAuthoring());
      }
      workspacePath = result.path;
      fileStatus = `Saved ${workspaceName} (${result.bytesWritten.toLocaleString()} bytes)`;
      return "success";
    } catch (error) {
      globalError = commandError(error).message;
      return "failure";
    }
  }

  async function saveWorkspace(forceSaveAs = false): Promise<boolean> {
    const started = beginFileOperation(workspaceLifecycle, "save");
    if (!started.accepted) {
      fileStatus = "Finish the current file operation before saving.";
      return false;
    }
    setWorkspaceLifecycle(started.state);
    const operationId = started.state.activeOperation!.id;
    const outcome = await saveWorkspaceBody(forceSaveAs);
    if (outcome === "success") setWorkspaceLifecycle(markWorkspaceSaved(workspaceLifecycle));
    setWorkspaceLifecycle(completeFileOperation(workspaceLifecycle, operationId).state);
    return outcome === "success";
  }

  function auxiliaryOverlayOpen(): boolean {
    return commandPaletteOpen || examplesGalleryOpen || helpOpen ||
      tutorialState.phase !== "idle" || pendingTruthTableExport !== null;
  }

  function dismissAuxiliaryOverlays(): void {
    commandPaletteOpen = false;
    examplesGalleryOpen = false;
    helpOpen = false;
    pendingTruthTableExport = null;
    if (tutorialState.phase !== "idle") handleTutorialEvent({ type: "skip" });
  }

  function requestWorkspaceAction(action: WorkspaceAction): void {
    const transition = reduceWorkspaceAction(workspaceLifecycle, action, {
      auxiliaryOverlayOpen: auxiliaryOverlayOpen(),
    });
    if (!transition.accepted) {
      if (transition.reason === "busy") {
        fileStatus = "Finish the current file operation before changing or closing the workspace.";
      }
      return;
    }
    setWorkspaceLifecycle(transition.state);
    if (transition.dismissAuxiliaryOverlays) dismissAuxiliaryOverlays();
    if (transition.effect?.type === "act") void performWorkspaceAction(transition.effect);
  }

  async function continueUnsavedAfterSave(): Promise<void> {
    const transition = decideUnsavedChanges(workspaceLifecycle, "save");
    if (!transition.accepted || transition.effect?.type !== "save") return;
    setWorkspaceLifecycle(transition.state);
    const outcome = await saveWorkspaceBody();
    const completed = completeLifecycleSave(
      workspaceLifecycle,
      transition.effect.operationId,
      outcome,
    );
    setWorkspaceLifecycle(completed.state);
    if (completed.effect?.type === "act") await performWorkspaceAction(completed.effect);
  }

  async function discardUnsavedAndContinue(): Promise<void> {
    const transition = decideUnsavedChanges(workspaceLifecycle, "discard");
    if (!transition.accepted) return;
    setWorkspaceLifecycle(transition.state);
    if (transition.effect?.type === "act") await performWorkspaceAction(transition.effect);
  }

  function cancelUnsavedAction(): void {
    const transition = decideUnsavedChanges(workspaceLifecycle, "cancel");
    if (transition.accepted) setWorkspaceLifecycle(transition.state);
  }

  async function performWorkspaceAction(effect: Extract<LifecycleEffect, { type: "act" }>): Promise<void> {
    globalError = null;
    let outcome: OperationOutcome = "success";
    try {
      if (effect.action === "new") {
        await applyWorkspaceDocument(await workspaceNew());
      } else if (effect.action === "open") {
        const path = await pickOpenPath("workspace");
        if (path === null) outcome = "cancelled";
        else await applyWorkspaceDocument(await workspaceOpen(path));
      } else {
        await exitApplication();
      }
    } catch (error) {
      outcome = "failure";
      globalError = commandError(error).message;
    }
    const completed = completeWorkspaceAction(workspaceLifecycle, effect.operationId, outcome);
    if (completed.accepted) setWorkspaceLifecycle(completed.state);
  }

  async function runExclusiveFileOperation<T>(
    kind: FileOperationKind,
    operation: () => Promise<T>,
  ): Promise<T | null> {
    const started = beginFileOperation(workspaceLifecycle, kind);
    if (!started.accepted) {
      fileStatus = "Finish the current file operation before starting another one.";
      return null;
    }
    setWorkspaceLifecycle(started.state);
    const operationId = started.state.activeOperation!.id;
    try {
      globalError = null;
      return await operation();
    } catch (error) {
      globalError = commandError(error).message;
      return null;
    } finally {
      const completed = completeFileOperation(workspaceLifecycle, operationId);
      if (completed.accepted) setWorkspaceLifecycle(completed.state);
    }
  }

  async function importPortableLogic(): Promise<void> {
    await runExclusiveFileOperation("importLogic", async () => {
      const path = await pickOpenPath("logic");
      if (path === null) return;
      editor = await portableLogicImport(path);
      recordEditorHistory(editor);
      markDraftChanged();
      activeTab = "editor";
      fileStatus = "Portable logic imported as an unapplied draft";
    });
  }

  async function exportPortableLogic(): Promise<void> {
    await runExclusiveFileOperation("exportLogic", async () => {
      const path = await pickSavePath("logic", `${editor?.id || "custom-logic"}.tinylogic-logic`);
      if (path === null) return;
      const result = await portableLogicExport(path);
      fileStatus = `Exported portable logic (${result.bytesWritten.toLocaleString()} bytes)`;
    });
  }

  async function exportMarkdown(): Promise<void> {
    await runExclusiveFileOperation("exportMarkdown", async () => {
      const path = await pickSavePath("markdown", "TinyLogic-report.md");
      if (path === null) return;
      const result = await exportMarkdownReport(path, workspaceAuthoring());
      fileStatus = `Exported Markdown report (${result.bytesWritten.toLocaleString()} bytes)`;
    });
  }

  async function exportCurrentTruthTable(): Promise<void> {
    if (parseResult === null || fuzzySelected) {
      globalError = "Truth-table CSV export requires a valid Boolean or finite formula.";
      return;
    }
    const plan = await runExclusiveFileOperation("planTruthTable", async () => {
      const rowLimit = 1_048_576;
      return planTruthTableCsv(formula, selectedLogicId, rowLimit);
    });
    if (plan === null) return;
    if (plan.totalRows > 100_000 || plan.truncated) {
      pendingTruthTableExport = plan;
      return;
    }
    await writeTruthTableExport(plan);
  }

  async function confirmTruthTableExport(): Promise<void> {
    const plan = pendingTruthTableExport;
    pendingTruthTableExport = null;
    if (plan !== null) await writeTruthTableExport(plan);
  }

  async function writeTruthTableExport(plan: TruthTableCsvPlanDto): Promise<void> {
    await runExclusiveFileOperation("exportTruthTable", async () => {
      const path = await pickSavePath("csv", "TinyLogic-truth-table.csv");
      if (path === null) return;
      const result = await exportTruthTableCsv(path, formula, selectedLogicId, plan.rowLimit);
      fileStatus = result.truncated
        ? `Exported ${result.exportedRows.toLocaleString()} rows; file is explicitly truncated`
        : `Exported ${result.exportedRows.toLocaleString()} truth-table rows`;
    });
  }

  function fuzzySource(request: FuzzySampleRequest): string {
    if (request.target.kind === "formula") return request.target.formula;
    switch (request.target.primitive) {
      case "not": return "!x";
      case "and": return "x & y";
      case "or": return "x | y";
      case "implies": return "x -> y";
      case "iff": return "x <-> y";
    }
  }

  async function exportCurrentFuzzySample(): Promise<void> {
    if (fuzzyLastRequest === null) {
      globalError = "Run a sampled analysis in Fuzzy Lab before exporting sampled CSV data.";
      return;
    }
    const request = fuzzyLastRequest;
    await runExclusiveFileOperation("exportFuzzy", async () => {
      const path = await pickSavePath("csv", "TinyLogic-fuzzy-sample.csv");
      if (path === null) return;
      const result = await exportFuzzySampleCsv(path, fuzzySource(request), {
        familyId: request.familyIds[0] ?? selectedFuzzyFamilyId,
        assignments: Object.entries(fuzzyAssignments).map(([variable, value]) => ({
          variable,
          value,
        })),
        sample: {
          varyingVariables: [request.xVariable, request.yVariable].filter(
            (value): value is string => value !== null,
          ),
          fixedAssignments: Object.entries(request.fixedAssignments).map(
            ([variable, value]) => ({ variable, value }),
          ),
          resolutionX: request.resolution,
          resolutionY: request.yVariable === null ? null : request.resolution,
        },
      });
      fileStatus = `Exported ${result.exportedRows.toLocaleString()} sampled fuzzy rows`;
    });
  }

  function readTutorialPreference(): TutorialPreference {
    try {
      const stored = localStorage.getItem(tutorialPreferenceKey);
      if (stored === null) return { automaticallyPresent: true, firstRunOfferSeen: false };
      const parsed = JSON.parse(stored) as Partial<TutorialPreference>;
      if (
        typeof parsed.automaticallyPresent !== "boolean" ||
        typeof parsed.firstRunOfferSeen !== "boolean"
      ) {
        return { automaticallyPresent: true, firstRunOfferSeen: false };
      }
      return {
        automaticallyPresent: parsed.automaticallyPresent,
        firstRunOfferSeen: parsed.firstRunOfferSeen,
      };
    } catch {
      return { automaticallyPresent: true, firstRunOfferSeen: false };
    }
  }

  function persistTutorialPreference(preference: TutorialPreference): void {
    try {
      localStorage.setItem(tutorialPreferenceKey, JSON.stringify(preference));
    } catch {
      // A storage-disabled WebView must never turn optional onboarding into a blocker.
    }
  }

  async function handleTutorialEvent(event: TutorialEvent): Promise<void> {
    tutorialState = reduceTutorialState(tutorialState, event);
    persistTutorialPreference(tutorialState.preference);
    if (event.type === "start" || event.type === "reopen") await prepareTutorialEvidence();
  }

  async function prepareTutorialEvidence(): Promise<void> {
    tutorialEvidence = { ...tutorialEvidence, pending: true, error: null };
    try {
      const source = "p ∨ ¬p";
      const k3 = logics.find((logic) => logic.selectionId === "k3");
      const unknown = k3?.values.find((value) => value.name === "U")?.id ?? 1;
      const [parsed, checked, trace] = await Promise.all([
        parseFormula(source),
        validity(source, "k3"),
        evaluationTrace(source, "k3", [unknown]),
      ]);
      const matrixStep = [...trace.steps].reverse().find((step) => step.matrix !== undefined);
      tutorialEvidence = {
        pending: false,
        error: null,
        canonical: parsed.canonicalSource,
        counterexample:
          checked.counterexample?.assignment
            .map((entry) => `${entry.variable} = ${entry.value.name}`)
            .join(", ") ?? "p = U",
        traceLines: trace.steps.map((step) => `${step.sourceLabel} = ${step.result.name}`),
        matrixCell:
          matrixStep === undefined
            ? null
            : `${matrixStep.operation.toUpperCase()}(${matrixStep.inputs
                .map((input) => input.value.name)
                .join(",")}) = ${matrixStep.result.name}`,
      };
    } catch (error) {
      tutorialEvidence = {
        ...tutorialEvidence,
        pending: false,
        error: commandError(error).message,
      };
    }
  }

  async function reopenTutorial(): Promise<void> {
    helpOpen = false;
    await tick();
    helpButton?.focus();
    await handleTutorialEvent({ type: "reopen" });
  }

  function finishTutorial(destination: "workbench" | "editor" | "synthesis"): void {
    void handleTutorialEvent({ type: "complete" });
    void selectTab(destination);
  }

  async function editFormula(): Promise<void> {
    activeTab = "workbench";
    await tick();
    formulaInput?.focus();
  }

  function formulaChanged(): void {
    // Invalidate parser/evaluator responses immediately, before the debounce
    // starts the replacement request.
    parseRevision += 1;
    evaluationRevision += 1;
    parsePending = true;
    parseError = null;
    parseResult = null;
    clearFormulaResults();
    markPersistableChanged();
    if (parseTimer !== null) clearTimeout(parseTimer);
    parseTimer = setTimeout(() => void runParse(), 250);
  }

  function fuzzyFormulaChanged(source: string): void {
    formula = source;
    formulaChanged();
  }

  async function runParse(): Promise<void> {
    const revision = ++parseRevision;
    parsePending = true;
    parseError = null;
    if (formula.trim() === "") {
      parseResult = null;
      clearFormulaResults();
      parsePending = false;
      return;
    }
    try {
      const parsed = await parseFormula(formula);
      if (revision !== parseRevision) return;
      parseResult = parsed;
      if (fuzzySelected) {
        syncFuzzyAssignments(parsed.variables);
      } else {
        assignments = Object.fromEntries(
          parsed.variables.map((variable) => [
            variable,
            normalizedAssignment(assignments[variable]),
          ]),
        );
      }
      await runEvaluation();
    } catch (error) {
      if (revision !== parseRevision) return;
      parseResult = null;
      parseError = commandError(error);
    } finally {
      if (revision === parseRevision) parsePending = false;
    }
  }

  function normalizedAssignment(value: number | undefined): number {
    const logic = logics.find((candidate) => candidate.selectionId === selectedLogicId) ?? null;
    if (logic === null || value === undefined || value >= logic.valueCount) return 0;
    return value;
  }

  function clearFormulaResults(): void {
    evaluationResult = null;
    evaluationTraceResult = null;
    traceError = null;
    validityResult = null;
    equivalenceResult = null;
    tablePage = null;
    highlightedTableRow = null;
    structure = null;
    comparison = null;
    logicDiffResult = null;
    fuzzyEvaluationResult = null;
    fuzzyTraceResult = null;
    fuzzyError = null;
  }

  async function insertOperator(operator: OperatorInsert): Promise<void> {
    const insertion = insertFormulaOperator(
      formula,
      formulaInput.selectionStart,
      formulaInput.selectionEnd,
      operator,
    );
    formula = insertion.text;
    formulaChanged();
    await tick();
    formulaInput.focus();
    formulaInput.setSelectionRange(insertion.selectionStart, insertion.selectionEnd);
  }

  async function insertDerivedOperator(operator: DerivedOperatorInsert): Promise<void> {
    const insertion = insertDerivedFormulaOperator(
      formula,
      formulaInput.selectionStart,
      formulaInput.selectionEnd,
      operator,
    );
    formula = insertion.text;
    derivedExpansion = `${operator.toUpperCase()} = ${DERIVED_OPERATOR_EXPANSIONS[operator]}`;
    formulaChanged();
    await tick();
    formulaInput.focus();
    formulaInput.setSelectionRange(insertion.selectionStart, insertion.selectionEnd);
  }

  async function selectLogic(): Promise<void> {
    await chooseSemantics(selectedLogicId);
  }

  async function setAssignment(variable: string, event: Event): Promise<void> {
    assignments = {
      ...assignments,
      [variable]: Number((event.currentTarget as HTMLSelectElement).value),
    };
    evaluationTraceResult = null;
    traceError = null;
    markPersistableChanged();
    await runEvaluation();
  }

  function syncFuzzyAssignments(variables: readonly string[]): void {
    fuzzyAssignments = Object.fromEntries(
      variables.map((variable) => {
        const existing = fuzzyAssignments[variable];
        return [
          variable,
          existing !== undefined && Number.isFinite(existing) ? existing : 0.5,
        ];
      }),
    );
  }

  function fuzzyAssignmentDtos(variables: readonly string[]) {
    return variables.map((variable) => ({
      variable,
      value: fuzzyAssignments[variable] ?? 0.5,
    }));
  }

  async function setFuzzyAssignment(variable: string, value: number): Promise<void> {
    fuzzyAssignments = { ...fuzzyAssignments, [variable]: value };
    fuzzyTraceResult = null;
    traceError = null;
    markPersistableChanged();
    await runEvaluation();
  }

  async function runEvaluation(): Promise<void> {
    if (parseResult === null) return;
    if (fuzzySelected) {
      const revision = ++evaluationRevision;
      evaluationPending = true;
      fuzzyError = null;
      try {
        const result = await evaluateFuzzyFormula(
          formula,
          selectedFuzzyFamilyId,
          fuzzyAssignmentDtos(parseResult.variables),
        );
        if (revision === evaluationRevision) fuzzyEvaluationResult = result;
      } catch (error) {
        if (revision === evaluationRevision) fuzzyError = commandError(error).message;
      } finally {
        if (revision === evaluationRevision) evaluationPending = false;
      }
      return;
    }
    const revision = ++evaluationRevision;
    evaluationPending = true;
    evaluationError = null;
    try {
      const assignment = parseResult.variables.map((variable) => assignments[variable] ?? 0);
      const result = await evaluateFormula(formula, selectedLogicId, assignment);
      if (revision === evaluationRevision) evaluationResult = result;
    } catch (error) {
      if (revision === evaluationRevision) evaluationError = commandError(error).message;
    } finally {
      if (revision === evaluationRevision) evaluationPending = false;
    }
  }

  async function runTrace(): Promise<void> {
    if (parseResult === null) return;
    tracePending = true;
    traceError = null;
    try {
      if (fuzzySelected) {
        fuzzyTraceResult = await fuzzyEvaluationTrace(
          formula,
          selectedFuzzyFamilyId,
          fuzzyAssignmentDtos(parseResult.variables),
        );
        return;
      }
      const assignment = parseResult.variables.map((variable) => assignments[variable] ?? 0);
      evaluationTraceResult = await evaluationTrace(formula, selectedLogicId, assignment);
    } catch (error) {
      traceError = commandError(error).message;
    } finally {
      tracePending = false;
    }
  }

  async function requestFuzzySamples(request: FuzzySampleRequest): Promise<void> {
    fuzzyBusy = true;
    fuzzyError = null;
    try {
      const source = fuzzySource(request);
      fuzzySamples = await sampleFuzzyFormula(
        source,
        [...request.familyIds],
        request.xVariable,
        request.yVariable,
        Object.entries(request.fixedAssignments).map(([variable, value]) => ({
          variable,
          value,
        })),
        request.resolution,
      );
      fuzzyLastRequest = {
        ...request,
        familyIds: [...request.familyIds],
        fixedAssignments: { ...request.fixedAssignments },
      };
      const primaryFamily = request.familyIds[0];
      if (primaryFamily !== undefined) selectedSemantics = `fuzzy:${primaryFamily}`;
      markPersistableChanged();
    } catch (error) {
      fuzzyError = commandError(error).message;
    } finally {
      fuzzyBusy = false;
    }
  }

  function orderedFuzzyFamilies(): FuzzyFamilyDto[] {
    return [
      ...fuzzyFamilies.filter((family) => family.id === selectedFuzzyFamilyId),
      ...fuzzyFamilies.filter((family) => family.id !== selectedFuzzyFamilyId),
    ];
  }

  async function inspectTraceMatrix(coordinate: MatrixCoordinateDto): Promise<void> {
    if (coordinate.coordinateSpace === "editorKey") {
      editorFocus = coordinate;
      activeTab = "editor";
      return;
    }
    inspectionOperator = coordinate.operator;
    inspectionFocusCells = [coordinate];
    activeTab = "logic";
    await loadLogicLab();
  }

  async function inspectPropertyCells(coordinates: MatrixCoordinateDto[]): Promise<void> {
    const first = coordinates[0];
    if (first === undefined) return;
    inspectionOperator = first.operator;
    inspectionFocusCells = coordinates;
    activeTab = "logic";
    await loadLogicLab();
  }

  function isInspectionFocus(operator: EditorOperator, row: number, column?: number): boolean {
    return inspectionFocusCells.some(
      (coordinate) =>
        coordinate.operator === operator &&
        coordinate.row === row &&
        (coordinate.column ?? undefined) === column,
    );
  }

  async function runValidity(): Promise<void> {
    if (fuzzySelected) {
      validityError = "Continuous fuzzy validity is not inferred from a finite grid. Use Fuzzy Lab for sampled exploration.";
      return;
    }
    validityPending = true;
    validityError = null;
    try {
      validityResult = await validity(formula, selectedLogicId);
    } catch (error) {
      validityError = commandError(error).message;
    } finally {
      validityPending = false;
    }
  }

  async function runEquivalence(): Promise<void> {
    if (fuzzySelected) {
      equivalenceError = "TinyLogic does not present sampled fuzzy equality as a proof of continuous equivalence.";
      return;
    }
    equivalencePending = true;
    equivalenceError = null;
    try {
      equivalenceResult = await equivalence(formula, rightFormula, selectedLogicId);
    } catch (error) {
      equivalenceError = commandError(error).message;
    } finally {
      equivalencePending = false;
    }
  }

  async function loadTable(
    start = Number(tableStartInput),
    witnessRow: number | null = null,
  ): Promise<void> {
    if (fuzzySelected) {
      tablePage = null;
      tableError = "Truth Table requires Boolean or finite semantics. Select a finite semantics to load rows.";
      return;
    }
    tablePending = true;
    tableError = null;
    try {
      const requested = Number.isFinite(start) ? Math.max(0, Math.trunc(start)) : 0;
      tablePage = await truthTablePage(formula, selectedLogicId, requested, pageSize);
      tableStartInput = String(tablePage.start);
      highlightedTableRow =
        witnessRow !== null && witnessRow >= tablePage.start && witnessRow < tablePage.end
          ? witnessRow
          : null;
    } catch (error) {
      tableError = commandError(error).message;
    } finally {
      tablePending = false;
    }
  }

  async function loadStructure(): Promise<void> {
    structurePending = true;
    structureError = null;
    try {
      structure = await formulaStructure(formula);
    } catch (error) {
      structureError = commandError(error).message;
    } finally {
      structurePending = false;
    }
  }

  async function runComparison(): Promise<void> {
    comparisonPending = true;
    comparisonError = null;
    try {
      comparison = await compareLogics(formula, comparisonIds);
    } catch (error) {
      comparisonError = commandError(error).message;
    } finally {
      comparisonPending = false;
    }
  }

  async function runLogicDiff(): Promise<void> {
    logicDiffPending = true;
    logicDiffError = null;
    try {
      logicDiffResult = await logicDiff(diffLogicA, diffLogicB);
    } catch (error) {
      logicDiffError = commandError(error).message;
    } finally {
      logicDiffPending = false;
    }
  }

  function toggleComparison(logicId: string, checked: boolean): void {
    comparisonIds = checked
      ? [...new Set([...comparisonIds, logicId])]
      : comparisonIds.filter((candidate) => candidate !== logicId);
  }

  async function runSeparator(): Promise<void> {
    separatorPending = true;
    separatorError = null;
    try {
      separatorResult = await findSeparator(separatorLogicA, separatorLogicB, {
        variableCount: separatorVariableCount,
        maxFormulaSize: separatorMaxSize,
        candidateBudget: separatorBudget,
        maxExhaustiveRows: 1_048_576,
        maxSemanticRows: separatorSemanticBudget,
      });
    } catch (error) {
      separatorError = commandError(error).message;
    } finally {
      separatorPending = false;
    }
  }

  async function loadLogicLab(): Promise<void> {
    logicLabPending = true;
    logicLabError = null;
    try {
      [inspection, algebra] = await Promise.all([
        inspectLogic(selectedLogicId),
        analyzeLogic(selectedLogicId),
      ]);
    } catch (error) {
      logicLabError = commandError(error).message;
    } finally {
      logicLabPending = false;
    }
  }

  async function selectTab(tab: TabId): Promise<void> {
    const request = resolveSectionNavigation(tab, fuzzySelected);
    if (request.switchToFiniteSemantics) {
      // Truth tables are finite-only. Restore the last finite selection first,
      // but preserve the user's requested destination instead of redirecting
      // back to Fuzzy Lab.
      await chooseSemantics(selectedLogicId);
    }
    const next = request.section;
    activeTab = next;
    if (!canQuery && next !== "editor" && next !== "synthesis" && next !== "fuzzy") return;
    if (next === "table" && tablePage === null) await loadTable(0);
    if (next === "structure" && structure === null) await loadStructure();
    if (next === "logic" && algebra === null) await loadLogicLab();
  }

  async function showWitnessRow(
    rowIndex: number,
    logicSelectionId = selectedLogicId,
    source = formula,
  ): Promise<void> {
    if (source !== formula || logicSelectionId !== selectedLogicId) {
      formula = source;
      await selectFiniteSemantics(logicSelectionId);
      parseRevision += 1;
      evaluationRevision += 1;
      if (parseTimer !== null) clearTimeout(parseTimer);
      clearFormulaResults();
      await runParse();
      if (parseResult === null) return;
    }
    activeTab = "table";
    const start = witnessPageStart(rowIndex, pageSize);
    tableStartInput = String(start);
    await loadTable(start, rowIndex);
  }

  async function exploreWitness(
    assignment: AssignmentValueDto[],
    rowIndex: number,
    logicSelectionId = selectedLogicId,
    source = formula,
  ): Promise<void> {
    if (source !== formula || logicSelectionId !== selectedLogicId || parseResult === null) {
      formula = source;
      await selectFiniteSemantics(logicSelectionId);
      parseRevision += 1;
      evaluationRevision += 1;
      if (parseTimer !== null) clearTimeout(parseTimer);
      clearFormulaResults();
      await runParse();
      if (parseResult === null) return;
    }
    assignments = Object.fromEntries(
      assignment.map((entry) => [entry.variable, entry.value.id]),
    );
    const start = witnessPageStart(rowIndex, pageSize);
    tableStartInput = String(start);
    await loadTable(start, rowIndex);
    activeTab = "workbench";
    await runEvaluation();
    await runTrace();
  }

  async function exploreTableRow(row: TruthTableRowDto): Promise<void> {
    assignments = Object.fromEntries(
      row.assignment.map((entry) => [entry.variable, entry.value.id]),
    );
    highlightedTableRow = row.rowIndex;
    activeTab = "workbench";
    await runEvaluation();
    await runTrace();
  }

  function showSeparatorWitnessRow(selectionId: string, rowIndex: number): void {
    const separatorSource = separatorResult?.separator?.formula;
    if (separatorSource !== undefined && logics.some((logic) => logic.selectionId === selectionId)) {
      void showWitnessRow(rowIndex, selectionId, separatorSource);
    }
  }

  function tableWindow() {
    return pageWindow(
      tablePage?.totalRows ?? 0,
      tablePage?.start ?? Number(tableStartInput),
      pageSize,
    );
  }

  function matrixRows(): number[][] | null {
    if (inspection === null || inspectionOperator === "not") return null;
    return inspection[inspectionOperator];
  }

  async function mutateEditor(action: () => Promise<EditorSnapshotDto>): Promise<void> {
    editorBusy = true;
    editorError = null;
    try {
      const next = await action();
      editor = next;
      recordEditorHistory(next);
      markDraftChanged();
    } catch (error) {
      editorError = commandError(error).message;
    } finally {
      editorBusy = false;
    }
  }

  async function createEditor(id: string, name: string): Promise<void> {
    await mutateEditor(() => editorNew(id, name));
  }

  async function cloneEditor(logicId: string): Promise<void> {
    await mutateEditor(() => editorCloneBuiltin(logicId));
  }

  async function addEditorValue(name: string): Promise<void> {
    editorBusy = true;
    editorError = null;
    try {
      editor = (await editorAddValue(name)).snapshot;
      recordEditorHistory(editor);
      markDraftChanged();
    } catch (error) {
      editorError = commandError(error).message;
    } finally {
      editorBusy = false;
    }
  }

  async function useCustomLogic(): Promise<void> {
    editorBusy = true;
    editorError = null;
    try {
      editor = await editorUseCustom();
      markDraftApplied();
      if (editor.compiledCustom !== undefined) {
        logics = await listLogics();
        await selectFiniteSemantics(editor.compiledCustom.selectionId);
        activeTab = "workbench";
        clearFormulaResults();
        if (parseResult !== null) await runEvaluation();
      }
    } catch (error) {
      editorError = commandError(error).message;
    } finally {
      editorBusy = false;
    }
  }

  async function undoEditor(): Promise<void> {
    if (editorHistory === null || !canUndo(editorHistory)) return;
    const next = undoHistory(editorHistory);
    editorBusy = true;
    editorError = null;
    try {
      editor = await editorRestoreSnapshot(next.present);
      editorHistory = next;
      markDraftChanged();
    } catch (error) {
      editorError = commandError(error).message;
    } finally {
      editorBusy = false;
    }
  }

  async function redoEditor(): Promise<void> {
    if (editorHistory === null || !canRedo(editorHistory)) return;
    const next = redoHistory(editorHistory);
    editorBusy = true;
    editorError = null;
    try {
      editor = await editorRestoreSnapshot(next.present);
      editorHistory = next;
      markDraftChanged();
    } catch (error) {
      editorError = commandError(error).message;
    } finally {
      editorBusy = false;
    }
  }

  function unknownEditorCells(operator: EditorOperator): MatrixCoordinateDto[] {
    if (editor === null) return [];
    if (operator === "not") {
      return editor.matrices.not
        .filter((cell) => cell.output === null)
        .map((cell) => ({ coordinateSpace: "editorKey", operator, row: cell.row }));
    }
    return editor.matrices[operator]
      .filter((cell) => cell.output === null)
      .map((cell) => ({
        coordinateSpace: "editorKey",
        operator,
        row: cell.row,
        column: cell.column,
      }));
  }

  async function clearEditorOperator(operator: EditorOperator): Promise<void> {
    if (editor === null) return;
    editorBusy = true;
    editorError = null;
    synthesizedEditorCells = [];
    try {
      if (operator === "not") {
        for (const cell of [...editor.matrices.not]) {
          editor = await editorSetCell(operator, cell.row, null, null);
        }
      } else {
        for (const cell of [...editor.matrices[operator]]) {
          editor = await editorSetCell(operator, cell.row, cell.column, null);
        }
      }
      recordEditorHistory(editor);
      markDraftChanged();
    } catch (error) {
      editorError = commandError(error).message;
    } finally {
      editorBusy = false;
    }
  }

  async function estimateSynthesis(request: SynthesisRequestDto): Promise<void> {
    synthesisBusy = true;
    synthesisError = null;
    synthesisCandidateResult = null;
    synthesisOperator = request.operator;
    synthesisRequestState = request;
    markPersistableChanged();
    try {
      synthesisEstimateResult = await synthesisEstimate(request);
    } catch (error) {
      synthesisEstimateResult = null;
      synthesisError = commandError(error).message;
    } finally {
      synthesisBusy = false;
    }
  }

  async function startSynthesis(request: SynthesisRequestDto): Promise<void> {
    synthesisBusy = true;
    synthesisError = null;
    synthesisCandidateResult = null;
    synthesisOperator = request.operator;
    synthesisRequestState = request;
    markPersistableChanged();
    synthesisUnknownCells = unknownEditorCells(request.operator);
    synthesizedEditorCells = [];
    if (synthesisPollTimer !== null) clearTimeout(synthesisPollTimer);
    try {
      const started = await synthesisStart(request);
      synthesisJobId = started.jobId;
      synthesisEstimateResult = started.estimate;
      const initialJob = await synthesisPoll(started.jobId);
      synthesisJob = initialJob;
      if (initialJob.status === "running") {
        scheduleSynthesisPoll(started.jobId);
      } else if (initialJob.candidateCount > 0) {
        // Tiny, fully propagated searches can finish before the first UI poll.
        // Select their first candidate just as the asynchronous poll path does.
        await inspectSynthesisCandidate(0);
      }
    } catch (error) {
      synthesisJobId = null;
      synthesisJob = null;
      synthesisError = commandError(error).message;
    } finally {
      synthesisBusy = false;
    }
  }

  function scheduleSynthesisPoll(jobId: number): void {
    if (synthesisJob?.status !== "running" || synthesisJobId !== jobId) return;
    synthesisPollTimer = setTimeout(() => void pollSynthesisJob(jobId), 120);
  }

  async function pollSynthesisJob(jobId: number): Promise<void> {
    if (synthesisJobId !== jobId) return;
    try {
      const next = await synthesisPoll(jobId);
      if (synthesisJobId !== jobId) return;
      synthesisJob = next;
      if (next.status === "running") {
        scheduleSynthesisPoll(jobId);
      } else if (next.candidateCount > 0) {
        await inspectSynthesisCandidate(0);
      }
    } catch (error) {
      synthesisError = commandError(error).message;
    }
  }

  async function cancelSynthesisJob(): Promise<void> {
    if (synthesisJobId === null) return;
    synthesisError = null;
    try {
      synthesisJob = await synthesisCancel(synthesisJobId);
      scheduleSynthesisPoll(synthesisJobId);
    } catch (error) {
      synthesisError = commandError(error).message;
    }
  }

  async function inspectSynthesisCandidate(index: number): Promise<void> {
    if (synthesisJobId === null) return;
    const revision = ++synthesisCandidateRevision;
    synthesisBusy = true;
    synthesisError = null;
    try {
      const result = await synthesisCandidate(synthesisJobId, index);
      if (revision === synthesisCandidateRevision) synthesisCandidateResult = result;
    } catch (error) {
      synthesisError = commandError(error).message;
    } finally {
      if (revision === synthesisCandidateRevision) synthesisBusy = false;
    }
  }

  async function openSynthesisCandidate(index: number): Promise<void> {
    if (synthesisJobId === null) return;
    synthesisBusy = true;
    synthesisError = null;
    try {
      editor = await synthesisCandidateToEditor(synthesisJobId, index);
      recordEditorHistory(editor);
      markDraftChanged();
      synthesizedEditorCells = [...synthesisUnknownCells];
      editorFocus = synthesizedEditorCells[0] ?? null;
      activeTab = "editor";
    } catch (error) {
      synthesisError = commandError(error).message;
    } finally {
      synthesisBusy = false;
    }
  }

  async function pinSynthesisCandidate(index: number): Promise<void> {
    if (synthesisJobId === null) return;
    synthesisBusy = true;
    synthesisError = null;
    try {
      pinnedCandidateSummaries = await synthesisPinCandidate(
        synthesisJobId,
        index,
        synthesisCandidateResult?.logic.name ?? null,
      );
      const document = await workspaceSnapshot();
      pinnedCandidates = document.authoring.pinnedCandidates;
      markPersistableChanged();
      fileStatus = "Synthesis candidate pinned to the workspace";
    } catch (error) {
      synthesisError = commandError(error).message;
    } finally {
      synthesisBusy = false;
    }
  }

  function handleGlobalKeydown(event: KeyboardEvent): void {
    const command = event.ctrlKey || event.metaKey;
    const key = event.key.toLocaleLowerCase();
    const overlayOpen =
      commandPaletteOpen ||
      examplesGalleryOpen ||
      helpOpen ||
      tutorialState.phase !== "idle" ||
      unsavedDialogOpen ||
      pendingTruthTableExport !== null;
    if (overlayOpen && (command || event.key === "F1")) {
      event.preventDefault();
      return;
    }
    if (command && key === "k") {
      event.preventDefault();
      if (helpOpen || tutorialState.phase !== "idle" || unsavedDialogOpen) return;
      examplesGalleryOpen = false;
      commandPaletteOpen = true;
    } else if (command && key === "s") {
      event.preventDefault();
      void saveWorkspace(event.shiftKey);
    } else if (command && key === "o") {
      event.preventDefault();
      requestWorkspaceAction("open");
    } else if (command && key === "n") {
      event.preventDefault();
      requestWorkspaceAction("new");
    } else if (
      command &&
      activeTab === "editor" &&
      !isTextEditingTarget(event.target) &&
      (key === "z" || key === "y")
    ) {
      event.preventDefault();
      if (key === "y" || (key === "z" && event.shiftKey)) void redoEditor();
      else void undoEditor();
    } else if (event.key === "F1") {
      event.preventDefault();
      if (tutorialState.phase === "idle" && !unsavedDialogOpen) helpOpen = true;
    } else if (event.key === "Escape") {
      commandPaletteOpen = false;
      examplesGalleryOpen = false;
    }
  }

  function openCommandPalette(): void {
    if (
      helpOpen ||
      examplesGalleryOpen ||
      tutorialState.phase !== "idle" ||
      unsavedDialogOpen ||
      pendingTruthTableExport !== null
    ) return;
    examplesGalleryOpen = false;
    commandPaletteOpen = true;
  }

  function openHelp(): void {
    if (
      commandPaletteOpen ||
      examplesGalleryOpen ||
      tutorialState.phase !== "idle" ||
      unsavedDialogOpen ||
      pendingTruthTableExport !== null
    ) return;
    helpOpen = true;
  }

  function toggleAdvancedMode(): void {
    advancedMode = !advancedMode;
  }

  function isTextEditingTarget(target: EventTarget | null): boolean {
    return target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLElement && target.isContentEditable);
  }

  async function loadFormulaExample(source: string, logicId: string): Promise<void> {
    formula = source;
    await selectFiniteSemantics(logicId);
    markPersistableChanged();
    parseRevision += 1;
    evaluationRevision += 1;
    if (parseTimer !== null) clearTimeout(parseTimer);
    clearFormulaResults();
    await runParse();
  }

  async function loadExample(id: LaboratoryExampleId): Promise<void> {
    switch (id) {
      case "classical-excluded-middle":
        await loadFormulaExample("p ∨ ¬p", "classical");
        activeTab = "workbench";
        await runValidity();
        break;
      case "classical-modus-ponens":
        await loadFormulaExample("(p ∧ (p → q)) → q", "classical");
        activeTab = "workbench";
        await runValidity();
        break;
      case "k3-excluded-middle":
        await loadFormulaExample("p ∨ ¬p", "k3");
        activeTab = "workbench";
        await runValidity();
        break;
      case "lp-paraconsistency":
        await loadFormulaExample("(p ∧ ¬p) → q", "lp");
        activeTab = "workbench";
        await runValidity();
        break;
      case "l3-implication":
        await loadFormulaExample("p → q", "l3");
        activeTab = "workbench";
        break;
      case "k3-lp-separator":
        separatorLogicA = "k3";
        separatorLogicB = "lp";
        activeTab = "compare";
        await runSeparator();
        break;
      case "evaluation-trace": {
        await loadFormulaExample("(p → q) ∧ ¬q", "k3");
        const exampleLogic = logics.find((logic) => logic.selectionId === "k3");
        const valueId = (name: string) => exampleLogic?.values.find((value) => value.name === name)?.id ?? 0;
        assignments = { p: valueId("U"), q: valueId("F") };
        activeTab = "workbench";
        await runEvaluation();
        await runTrace();
        break;
      }
      case "clone-k3":
        await cloneEditor("k3");
        synthesizedEditorCells = [];
        activeTab = "editor";
        break;
      case "break-associativity": {
        await cloneEditor("k3");
        const falseKey = editor?.values.find((value) => value.name === "F")?.key ?? 0;
        const unknownKey = editor?.values.find((value) => value.name === "U")?.key ?? 1;
        const trueKey = editor?.values.find((value) => value.name === "T")?.key ?? 2;
        await mutateEditor(() => editorSetCell("and", trueKey, unknownKey, falseKey));
        editorFocus = { coordinateSpace: "editorKey", operator: "and", row: trueKey, column: unknownKey };
        activeTab = "editor";
        break;
      }
      case "synthesize-classical-and":
        await cloneEditor("classical");
        await clearEditorOperator("and");
        synthesisEstimateResult = null;
        synthesisJob = null;
        synthesisCandidateResult = null;
        synthesisOperator = "and";
        activeTab = "synthesis";
        break;
    }
  }

  function paletteCommands(
    paletteLogics: LogicSummaryDto[],
    paletteSelectionId: string,
    paletteCanQuery: boolean,
    paletteCanOpenTruthTable: boolean,
    paletteEvaluationReady: boolean,
    paletteEditorAvailable: boolean,
  ) {
    const paletteLogic = paletteLogics.find((logic) => logic.selectionId === paletteSelectionId) ?? null;
    const finiteBuiltinSelected = paletteLogic !== null && !paletteLogic.boolean && !paletteLogic.custom;
    return [
      { id: "analyze-formula", label: "Analyze current formula", keywords: "evaluate validity", enabled: paletteCanQuery, run: async () => { activeTab = "workbench"; await runEvaluation(); await runValidity(); } },
      { id: "validity", label: "Check validity", keywords: "formula", enabled: paletteCanQuery, run: async () => { activeTab = "workbench"; await runValidity(); } },
      { id: "compare-formulas", label: "Compare formulas", keywords: "equivalence", enabled: paletteCanQuery, run: async () => { activeTab = "workbench"; await runEquivalence(); } },
      { id: "truth-table", label: "Open truth table", keywords: "rows", enabled: paletteCanOpenTruthTable, run: () => selectTab("table") },
      { id: "explain", label: "Explain current result", keywords: "trace", enabled: paletteCanQuery && paletteEvaluationReady, run: async () => { activeTab = "workbench"; await runTrace(); } },
      { id: "ast", label: "Show AST", keywords: "structure tree", enabled: paletteCanQuery, run: () => selectTab("structure") },
      { id: "dag", label: "Show DAG", keywords: "structure shared", enabled: paletteCanQuery, run: () => selectTab("structure") },
      { id: "analyze-logic", label: "Analyze current logic", keywords: "properties matrix", enabled: paletteLogic !== null && !paletteLogic.boolean, run: async () => { activeTab = "logic"; await loadLogicLab(); } },
      { id: "compare-k3", label: "Compare with K3", keywords: "logic", enabled: paletteCanQuery, run: async () => { comparisonIds = [...new Set([selectedLogicId, "k3"])]; compareMode = "across"; activeTab = "compare"; await runComparison(); } },
      { id: "compare-lp", label: "Compare with LP", keywords: "logic", enabled: paletteCanQuery, run: async () => { comparisonIds = [...new Set([selectedLogicId, "lp"])]; compareMode = "across"; activeTab = "compare"; await runComparison(); } },
      { id: "logic-diff", label: "Logic Diff", keywords: "matrix designation", enabled: true, run: async () => { compareMode = "diff"; activeTab = "compare"; await runLogicDiff(); } },
      { id: "separator", label: "Find separator", keywords: "bounded search", enabled: true, run: async () => { compareMode = "separator"; activeTab = "compare"; await runSeparator(); } },
      { id: "clone", label: "Clone current logic", keywords: "matrix editor", enabled: finiteBuiltinSelected, run: async () => { await cloneEditor(selectedLogicId); activeTab = "editor"; } },
      { id: "matrix-editor", label: "Open Matrix Editor", keywords: "edit", enabled: true, run: () => selectTab("editor") },
      { id: "synthesize", label: "Synthesize missing cells", keywords: "search constraints", enabled: paletteEditorAvailable, run: () => selectTab("synthesis") },
      { id: "synthesis-lab", label: "Open Synthesis Lab", keywords: "search", enabled: true, run: () => selectTab("synthesis") },
      { id: "fuzzy-lab", label: "Open Fuzzy Lab", keywords: "continuous sampled curve heatmap", enabled: true, run: () => selectTab("fuzzy") },
      { id: "examples", label: "Open Examples", keywords: "gallery", enabled: true, run: () => { examplesGalleryOpen = true; } },
    ];
  }
</script>

<svelte:head><title>TinyLogic Laboratory</title></svelte:head>
<svelte:window onkeydown={handleGlobalKeydown} />

<CommandPalette
  open={commandPaletteOpen}
    commands={paletteCommands(logics, selectedLogicId, canQuery && !fuzzySelected, canQuery, evaluationResult !== null, editor !== null)}
  onClose={() => (commandPaletteOpen = false)}
/>
<ExamplesGallery
  open={examplesGalleryOpen}
  examples={LABORATORY_EXAMPLES}
  onSelect={loadExample}
  onClose={() => (examplesGalleryOpen = false)}
/>
<HelpDrawer
  open={helpOpen}
  section={activeTab}
  onClose={() => (helpOpen = false)}
  onQuickStart={reopenTutorial}
/>
<QuickStartTutorial
  state={tutorialState}
  evidence={tutorialEvidence}
  onEvent={handleTutorialEvent}
  onFinish={finishTutorial}
/>
<UnsavedChangesDialog
  open={unsavedDialogOpen}
  actionLabel={pendingWorkspaceAction === "close" ? "closes" : pendingWorkspaceAction === "open" ? "opens another workspace" : "creates a new workspace"}
  busy={workspaceLifecycle.status === "saving"}
  onSave={continueUnsavedAfterSave}
  onDiscard={discardUnsavedAndContinue}
  onCancel={cancelUnsavedAction}
/>
<ConfirmationDialog
  open={pendingTruthTableExport !== null}
  title="Confirm large truth-table export"
  message={pendingTruthTableExport === null
    ? ""
    : `Export ${pendingTruthTableExport.exportedRows.toLocaleString()} of ${pendingTruthTableExport.totalRows.toLocaleString()} rows? The CSV is streamed and bounded; truncation is reported explicitly.`}
  confirmLabel="Export CSV"
  busy={fileBusy}
  onConfirm={confirmTruthTableExport}
  onCancel={() => (pendingTruthTableExport = null)}
/>

<main class="app-shell">
  <header class="app-header">
    <div class="brand-block">
      <div class="brand-mark" aria-hidden="true">TL</div>
      <div>
        <p class="eyebrow">Local computational instrument</p>
        <h1>TinyLogic</h1>
        <p class="subtitle">A local computational logic laboratory.</p>
      </div>
    </div>
    <div class="header-actions">
      <FileActions
        {workspaceName}
        workspaceDirty={workspaceChange.workspaceDirty}
        busy={fileBusy}
        onNew={() => requestWorkspaceAction("new")}
        onOpen={() => requestWorkspaceAction("open")}
        onSave={async () => { await saveWorkspace(); }}
        onSaveAs={async () => { await saveWorkspace(true); }}
        onImportLogic={importPortableLogic}
        onExportLogic={exportPortableLogic}
        onExportReport={exportMarkdown}
        onExportTruthTable={exportCurrentTruthTable}
        onExportFuzzy={exportCurrentFuzzySample}
      />
      <button type="button" onclick={openCommandPalette}>Commands <kbd>Ctrl K</kbd></button>
      <button type="button" onclick={() => (examplesGalleryOpen = true)}>Examples</button>
      <button bind:this={helpButton} type="button" onclick={openHelp}>Help <kbd>F1</kbd></button>
      <button type="button" class="mode-toggle" onclick={toggleAdvancedMode}>
        {advancedMode ? "Advanced" : "Normal"} mode
      </button>
    </div>
  </header>

  {#if globalError !== null}<div class="alert error" role="alert">{globalError}</div>{/if}
  {#if fileStatus !== null}<div class="file-status" role="status">{fileStatus}</div>{/if}

  <div class="laboratory-layout">
    <Navigation active={activeTab} onSelect={selectTab} />
    <div class="content-column">
  {#if activeTab === "workbench"}
  <section class="formula-bar" aria-labelledby="formula-heading">
    <div class="formula-heading-row">
      <div>
        <p class="eyebrow">Formula</p>
        <h2 id="formula-heading">Semantic workbench input</h2>
      </div>
      <SemanticsSelect
        value={selectedSemantics}
        {logics}
        {fuzzyFamilies}
        onChange={chooseSemantics}
      />
    </div>
    <label class="formula-label" for="formula-source">Propositional formula</label>
    <textarea
      id="formula-source"
      bind:this={formulaInput}
      bind:value={formula}
      rows="2"
      spellcheck="false"
      aria-describedby="parse-status syntax-help"
      oninput={formulaChanged}
    ></textarea>
    <div class="formula-tools">
      <div class="operator-buttons" aria-label="Insert logical operator">
        <button type="button" title="Insert NOT (!)" onclick={() => void insertOperator("not")}>¬</button>
        <button type="button" title="Insert AND (&)" onclick={() => void insertOperator("and")}>∧</button>
        <button type="button" title="Insert OR (|)" onclick={() => void insertOperator("or")}>∨</button>
        <button type="button" title="Insert implication (->)" onclick={() => void insertOperator("implies")}>→</button>
        <button type="button" title="Insert biconditional (<->)" onclick={() => void insertOperator("iff")}>↔</button>
      </div>
      <div class="derived-area">
        <span>Derived</span>
        <div class="operator-buttons derived-buttons" aria-label="Insert derived formula macro">
          {#each ["nand", "nor", "xor", "xnor"] as operator}
            <button
              type="button"
              title={`${operator.toUpperCase()} expands to ${DERIVED_OPERATOR_EXPANSIONS[operator as DerivedOperatorInsert]}`}
              onclick={() => void insertDerivedOperator(operator as DerivedOperatorInsert)}
            >{operator.toUpperCase()}</button>
          {/each}
        </div>
      </div>
      {#if derivedExpansion !== null}<p class="macro-expansion">Derived expansion: <code>{derivedExpansion}</code></p>{/if}
      <p id="syntax-help" class="syntax-help">
        ASCII, Unicode <code>¬ ∧ ∨ → ↔ ⊤ ⊥</code>, and limited LaTeX aliases are recognized.
      </p>
      <div id="parse-status" class="parse-status" role="status" aria-live="polite">
        {#if parsePending}
          <span class="pending-dot"></span> Checking…
        {:else if parseError !== null}
          <strong class="status-error">Parse error</strong>
          <span>{parsePresentation?.message ?? parseError.message}</span>
          {#if parsePresentation !== null}
            <pre class="parse-marker" aria-label="Marked formula position">{parsePresentation.sourceLine}
{parsePresentation.marker}</pre>
          {/if}
          {#if advancedMode && parseError.span !== undefined}
            <code>Diagnostic bytes {parseError.span.start}..{parseError.span.end}</code>
          {/if}
        {:else if parseResult !== null}
          <strong class="status-valid">Valid formula</strong>
          <span>{parseResult.variables.length} variable{parseResult.variables.length === 1 ? "" : "s"}</span>
          <span>Interpreted as: <code>{parseResult.canonicalSource}</code></span>
        {:else}
          <span>Enter a formula.</span>
        {/if}
      </div>
      {#if advancedMode && parseResult !== null}
        <p class="syntax-help">Diagnostics: {parseResult.info.compiledInstructionCount} instructions · {parseResult.info.registerCount} registers · {fuzzySelected ? "checked fuzzy scalar semantics" : currentLogic?.boolean ? "Boolean exhaustive backend Auto" : "finite scalar semantics"}.</p>
      {/if}
    </div>
  </section>
  {:else}
    <section class="formula-context" aria-label="Current formula and semantics">
      <div>
        <span>Formula</span>
        <code>{parseResult?.canonicalSource ?? formula}</code>
      </div>
      <SemanticsSelect
        value={selectedSemantics}
        {logics}
        {fuzzyFamilies}
        compact
        onChange={chooseSemantics}
      />
      <button type="button" onclick={() => void editFormula()}>Edit formula</button>
    </section>
  {/if}

  <div
    class="workspace"
    id={`panel-${activeTab}`}
    aria-label={`${activeTab} workspace`}
  >
    {#if activeTab !== "editor" && activeTab !== "synthesis" && activeTab !== "fuzzy" && !canQuery}
      <div class="empty-state">
        {#if formula.trim() === ""}
          <p class="eyebrow">Begin anywhere</p>
          <h2>Paste a formula to explore</h2>
          <p>ASCII, Unicode and the documented limited LaTeX aliases work immediately.</p>
          <div class="empty-actions">
            <button type="button" class="primary" onclick={() => void editFormula()}>Paste a formula</button>
            <button type="button" onclick={() => (examplesGalleryOpen = true)}>Try an example</button>
            <button type="button" onclick={reopenTutorial}>Quick Start</button>
          </div>
        {:else}
          <h2>Waiting for a valid formula</h2>
          <p>Correct the marked parser error above to enable semantic commands.</p>
        {/if}
      </div>
    {:else if activeTab === "workbench"}
      {#if fuzzySelected}
        <FuzzyWorkbench
          variables={parseResult?.variables ?? []}
          family={currentFuzzyFamily}
          assignments={fuzzyAssignments}
          evaluation={fuzzyEvaluationResult}
          trace={fuzzyTraceResult}
          {evaluationPending}
          {tracePending}
          advanced={advancedMode}
          evaluationError={fuzzyError}
          {traceError}
          onAssignment={setFuzzyAssignment}
          onTrace={runTrace}
          onOpenLab={() => selectTab("fuzzy")}
        />
      {:else}
      <div class="two-column">
        <section class="panel" aria-labelledby="evaluate-heading">
          <div class="panel-heading">
            <div><p class="eyebrow">One valuation</p><h2 id="evaluate-heading">Evaluate</h2></div>
            {#if evaluationPending}<span class="working">Evaluating…</span>{/if}
          </div>
          {#if parseResult !== null}
            <div class="assignment-grid">
              {#each parseResult.variables as variable}
                <label>
                  {variable}
                  <select
                    value={assignments[variable] ?? 0}
                    onchange={(event) => void setAssignment(variable, event)}
                  >
                    {#each currentLogic?.values ?? [] as value}
                      <option value={value.id}>{value.name}{advancedMode ? ` · ID ${value.id}` : ""}{value.designated ? " · designated" : ""}</option>
                    {/each}
                  </select>
                </label>
              {/each}
            </div>
          {/if}
          {#if evaluationError !== null}<div class="alert error" role="alert">{evaluationError}</div>{/if}
          {#if evaluationResult !== null}
            <div class="result-card" class:designated={evaluationResult.result.designated}>
              <span>Raw result</span>
              <strong>{evaluationResult.result.name}</strong>
              <small>{evaluationResult.result.designated ? "Designated" : "Not designated"} · {evaluationResult.logic.name}</small>
            </div>
            <button class="primary explain-button" type="button" disabled={tracePending} onclick={() => void runTrace()}>
              {tracePending ? "Explaining…" : "Explain Result"}
            </button>
            {#if highlightedTableRow !== null}
              <button type="button" onclick={() => void showWitnessRow(highlightedTableRow ?? 0)}>Show highlighted truth-table row {highlightedTableRow.toLocaleString()}</button>
            {/if}
          {/if}
          {#if traceError !== null}<div class="alert error" role="alert">{traceError}</div>{/if}
          {#if evaluationTraceResult !== null}
            <EvaluationTraceView trace={evaluationTraceResult} advanced={advancedMode} onInspectMatrix={(coordinate) => void inspectTraceMatrix(coordinate)} />
          {/if}
        </section>

        <section class="panel" aria-labelledby="validity-heading">
          <div class="panel-heading">
            <div><p class="eyebrow">All valuations</p><h2 id="validity-heading">Validity</h2></div>
            <button class="primary" type="button" disabled={validityPending} onclick={() => void runValidity()}>
              {validityPending ? "Analyzing…" : "Analyze validity"}
            </button>
          </div>
          {#if validityError !== null}<div class="alert error" role="alert">{validityError}</div>{/if}
          {#if validityResult !== null}
            <div class:success-card={validityResult.valid} class:failure-card={!validityResult.valid} class="verdict">
              <strong>{validityResult.valid ? "VALID" : "NOT VALID"}</strong>
              <span>
                {examinedRowCount(
                  validityResult.totalRows,
                  validityResult.counterexample?.rowIndex,
                ).toLocaleString()}
                of {validityResult.totalRows.toLocaleString()} rows examined
              </span>
            </div>
            {#if validityResult.counterexample !== undefined}
              <WitnessView
                title="First deterministic counterexample"
                assignment={validityResult.counterexample.assignment}
                results={[{ label: "Result", value: validityResult.counterexample.result }]}
                rowIndex={validityResult.counterexample.rowIndex}
                onShowRow={(rowIndex) => void showWitnessRow(rowIndex)}
                onExplore={() => void exploreWitness(validityResult?.counterexample?.assignment ?? [], validityResult?.counterexample?.rowIndex ?? 0)}
              />
            {/if}
          {/if}
        </section>
      </div>

      <section class="panel equivalence-panel" aria-labelledby="equivalence-heading">
        <div class="panel-heading">
          <div><p class="eyebrow">Raw-value equality</p><h2 id="equivalence-heading">Compare two formulas</h2></div>
          <button class="primary" type="button" disabled={equivalencePending} onclick={() => void runEquivalence()}>
            {equivalencePending ? "Comparing…" : "Check equivalence"}
          </button>
        </div>
        <label>
          Right-hand formula
          <input bind:value={rightFormula} spellcheck="false" oninput={markPersistableChanged} />
        </label>
        {#if equivalenceError !== null}<div class="alert error" role="alert">{equivalenceError}</div>{/if}
        {#if equivalenceResult !== null}
          <div class:success-card={equivalenceResult.equivalent} class:failure-card={!equivalenceResult.equivalent} class="verdict">
            <strong>{equivalenceResult.equivalent ? "EQUIVALENT" : "DIFFERENT"}</strong>
            <span>
              {examinedRowCount(
                equivalenceResult.totalRows,
                equivalenceResult.witness?.rowIndex,
              ).toLocaleString()}
              of {equivalenceResult.totalRows.toLocaleString()} rows examined
            </span>
          </div>
          {#if equivalenceResult.witness !== undefined}
            <WitnessView
              title="First raw-value difference"
              assignment={equivalenceResult.witness.assignment}
              results={[
                { label: "Left", value: equivalenceResult.witness.left },
                { label: "Right", value: equivalenceResult.witness.right },
              ]}
              rowIndex={equivalenceResult.witness.rowIndex}
              onShowRow={(rowIndex) => void showWitnessRow(rowIndex)}
              onExplore={() => void exploreWitness(equivalenceResult?.witness?.assignment ?? [], equivalenceResult?.witness?.rowIndex ?? 0)}
            />
          {/if}
        {/if}
      </section>
      {/if}
    {:else if activeTab === "table"}
      <section class="panel" aria-labelledby="table-heading">
        <div class="panel-heading">
          <div><p class="eyebrow">Range-addressed</p><h2 id="table-heading">Truth table</h2></div>
          <span class="working">100 rows per page</span>
        </div>
        <form class="pagination-form" onsubmit={(event) => { event.preventDefault(); void loadTable(); }}>
          <label>
            Direct row offset
            <input type="number" min="0" step="1" bind:value={tableStartInput} />
          </label>
          <button type="submit" disabled={tablePending}>Go to offset</button>
          <button type="button" disabled={tablePending || tablePage === null || tablePage.start === 0} onclick={() => void loadTable(previousPageStart(tableWindow()))}>Previous</button>
          <button type="button" disabled={tablePending || tablePage === null || tablePage.end >= tablePage.totalRows} onclick={() => void loadTable(nextPageStart(tableWindow()))}>Next</button>
        </form>
        {#if tableError !== null}<div class="alert error" role="alert">{tableError}</div>{/if}
        {#if tablePending}<p role="status">Loading bounded page…</p>{/if}
        {#if tablePage !== null}
          <p class="range-summary">
            Rows <strong>{tablePage.start.toLocaleString()}–{Math.max(tablePage.start, tablePage.end - 1).toLocaleString()}</strong>
            of {tablePage.totalRows.toLocaleString()}
          </p>
          <div class="table-scroll truth-table">
            <table>
              <thead><tr><th scope="col">Row</th>{#each tablePage.variables as variable}<th scope="col">{variable}</th>{/each}<th scope="col">Result</th><th scope="col">Status</th><th scope="col">Explore</th></tr></thead>
              <tbody>
                {#each tablePage.rows as row}
                  <tr class:highlighted-witness-row={row.rowIndex === highlightedTableRow}>
                    <th scope="row">
                      {row.rowIndex.toLocaleString()}
                      {#if row.rowIndex === highlightedTableRow}<span class="witness-row-label">Witness</span>{/if}
                    </th>
                    {#each row.assignment as entry}<td>{entry.value.name}</td>{/each}
                    <td><strong>{row.result.name}</strong></td>
                    <td>{row.result.designated ? "Designated" : "Not designated"}</td>
                    <td><button type="button" class="small-button" onclick={() => void exploreTableRow(row)}>Load + trace</button></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </section>
    {:else if activeTab === "structure"}
      <section class="panel" aria-labelledby="structure-heading">
        <div class="panel-heading"><div><p class="eyebrow">Syntax and compilation</p><h2 id="structure-heading">Formula structure</h2></div>{#if structurePending}<span class="working">Updating…</span>{/if}</div>
        {#if structureError !== null}<div class="alert error" role="alert">{structureError}</div>{/if}
        {#if structure !== null}
          <dl class="metric-grid">
            <div><dt>AST nodes</dt><dd>{structure.info.astNodeCount}</dd></div>
            <div><dt>AST depth</dt><dd>{structure.info.astDepth}</dd></div>
            <div><dt>DAG nodes</dt><dd>{structure.info.dagNodeCount}</dd></div>
            <div><dt>Instructions</dt><dd>{structure.info.compiledInstructionCount}</dd></div>
            <div><dt>Registers</dt><dd>{structure.info.registerCount}</dd></div>
            <div><dt>Shared savings</dt><dd>{structure.info.sharedSubexpressionSavings}</dd></div>
          </dl>
          <details class="operator-counts"><summary>Operator occurrence counts</summary><dl>{#each Object.entries(structure.info.operatorCounts) as [operator, count]}<div><dt>{operator}</dt><dd>{count}</dd></div>{/each}</dl></details>
          <div class="graph-grid">
            <GraphView graph={structure.ast} title="Immutable AST · tree depth" markerId="ast-arrow" advanced={advancedMode} />
            <GraphView graph={structure.dag} title="Compiled DAG · topological depth" markerId="dag-arrow" advanced={advancedMode} />
          </div>
        {/if}
      </section>
    {:else if activeTab === "compare"}
      <div class="compare-stack">
        <div class="subtabs compare-job-tabs" aria-label="Compare jobs">
          <button type="button" aria-pressed={compareMode === "across"} class:active={compareMode === "across"} onclick={() => (compareMode = "across")}>Across logics</button>
          <button type="button" aria-pressed={compareMode === "diff"} class:active={compareMode === "diff"} onclick={() => (compareMode = "diff")}>Logic Diff</button>
          <button type="button" aria-pressed={compareMode === "separator"} class:active={compareMode === "separator"} onclick={() => (compareMode = "separator")}>Separator</button>
        </div>
        {#if compareMode === "across"}
        <section class="panel" aria-labelledby="compare-heading">
          <div class="panel-heading"><div><p class="eyebrow">Independent domains</p><h2 id="compare-heading">Compare formula across logics</h2></div><button class="primary" type="button" disabled={comparisonPending || comparisonIds.length === 0} onclick={() => void runComparison()}>{comparisonPending ? "Comparing…" : "Compare selected"}</button></div>
          <fieldset class="logic-checks"><legend>Systems to compare</legend>{#each logics.filter((logic) => !logic.boolean) as logic}<label><input type="checkbox" checked={comparisonIds.includes(logic.selectionId)} onchange={(event) => toggleComparison(logic.selectionId, (event.currentTarget as HTMLInputElement).checked)} />{logic.name}</label>{/each}</fieldset>
          <p class="muted">Rows are enumerated independently in each truth-value domain; IDs are never treated as cross-domain mappings.</p>
          {#if comparisonError !== null}<div class="alert error" role="alert">{comparisonError}</div>{/if}
          {#if comparison !== null}
            <div class="comparison-grid">
              {#each comparison.comparisons as item}
                <article class="comparison-card">
                  <h3>{item.logic.name}</h3>
                  <p>{item.totalAssignments.toLocaleString()} assignments · {item.logic.valueCount} values</p>
                  {#if item.analysis.status === "exhaustiveBudgetExceeded"}
                    <div class="alert warning">Not computed: {item.analysis.requiredRows?.toLocaleString()} rows exceed {item.analysis.maximumRows?.toLocaleString()}.</div>
                  {:else if item.analysis.validity !== undefined}
                    <div class:status-valid={item.analysis.validity.valid} class:status-error={!item.analysis.validity.valid} class="comparison-verdict">{item.analysis.validity.valid ? "VALID" : "NOT VALID"}</div>
                    <p><strong>{item.analysis.designatedRows?.toLocaleString()}</strong> designated rows</p>
                    <ul class="distribution">{#each item.analysis.rawDistribution ?? [] as frequency}<li><span>{frequency.value.name}</span><strong>{frequency.rows.toLocaleString()}</strong></li>{/each}</ul>
                    {#if item.analysis.validity.counterexample !== undefined}
                      <WitnessView title="Counterexample" assignment={item.analysis.validity.counterexample.assignment} results={[{ label: "Result", value: item.analysis.validity.counterexample.result }]} rowIndex={item.analysis.counterexampleRow ?? item.analysis.validity.counterexample.rowIndex} onShowRow={(rowIndex) => void showWitnessRow(rowIndex, item.logic.selectionId, formula)} onExplore={() => void exploreWitness(item.analysis.validity?.counterexample?.assignment ?? [], item.analysis.counterexampleRow ?? item.analysis.validity?.counterexample?.rowIndex ?? 0, item.logic.selectionId, formula)} />
                    {/if}
                  {/if}
                </article>
              {/each}
            </div>
          {/if}
        </section>

        {:else if compareMode === "diff"}
        <section class="panel" aria-labelledby="diff-heading">
          <div class="panel-heading">
            <div><p class="eyebrow">Mapped finite structures</p><h2 id="diff-heading">Logic Diff</h2></div>
            <button class="primary" type="button" disabled={logicDiffPending} onclick={() => void runLogicDiff()}>{logicDiffPending ? "Comparing…" : "Compare structures"}</button>
          </div>
          <div class="separator-controls">
            <label>Logic A<select bind:value={diffLogicA}>{#each logics.filter((logic) => !logic.boolean) as logic}<option value={logic.selectionId}>{logic.name}</option>{/each}</select></label>
            <label>Logic B<select bind:value={diffLogicB}>{#each logics.filter((logic) => !logic.boolean) as logic}<option value={logic.selectionId}>{logic.name}</option>{/each}</select></label>
          </div>
          <p class="muted">Cells are aligned only with known correspondence, explicit mapping, shared editor identity, or a certified isomorphism.</p>
          {#if logicDiffError !== null}<div class="alert error" role="alert">{logicDiffError}</div>{/if}
          {#if logicDiffResult !== null}<LogicDiffView diff={logicDiffResult} advanced={advancedMode} />{/if}
        </section>

        {:else}
        <section class="panel" aria-labelledby="separator-heading">
          <div class="panel-heading"><div><p class="eyebrow">Bounded syntax search</p><h2 id="separator-heading">Validity separator</h2></div><button class="primary" type="button" disabled={separatorPending} onclick={() => void runSeparator()}>{separatorPending ? "Searching…" : "Search separator"}</button></div>
          <div class="separator-controls">
            <label>Logic A<select bind:value={separatorLogicA}>{#each logics.filter((logic) => !logic.boolean) as logic}<option value={logic.selectionId}>{logic.name}</option>{/each}</select></label>
            <label>Logic B<select bind:value={separatorLogicB}>{#each logics.filter((logic) => !logic.boolean) as logic}<option value={logic.selectionId}>{logic.name}</option>{/each}</select></label>
            <label>Variables<input type="number" min="0" max="2" bind:value={separatorVariableCount} /></label>
            <label>Maximum size<input type="number" min="1" max="10" bind:value={separatorMaxSize} /></label>
            <label>Candidate budget<input type="number" min="1" max="100000" bind:value={separatorBudget} /></label>
            <label>Semantic-row budget<input type="number" min="1" max="1000000000" bind:value={separatorSemanticBudget} /></label>
          </div>
          <p class="muted">A separator has different validity status in A and B. A bounded negative result is not a proof of non-existence.</p>
          {#if separatorError !== null}<div class="alert error" role="alert">{separatorError}</div>{/if}
          {#if separatorResult !== null}
            <div class="separator-result">
              <p><strong>{separatorResult.candidatesChecked.toLocaleString()}</strong> of {separatorResult.budget.toLocaleString()} candidates examined.</p>
              <p><strong>{separatorResult.semanticRowsCharged.toLocaleString()}</strong> of {separatorResult.semanticRowBudget.toLocaleString()} conservative semantic rows charged.</p>
              {#if separatorResult.status === "found" && separatorResult.separator !== undefined}
                <h3>Separator found · size {separatorResult.separator.size}</h3><code class="formula-result">{separatorResult.separator.formula}</code>
                <div class="separator-statuses"><div><strong>{separatorResult.separator.logicA.logicName}</strong><span>{separatorResult.separator.logicA.valid ? "VALID" : "NOT VALID"}</span></div><div><strong>{separatorResult.separator.logicB.logicName}</strong><span>{separatorResult.separator.logicB.valid ? "VALID" : "NOT VALID"}</span></div></div>
                {#each [separatorResult.separator.logicA, separatorResult.separator.logicB] as status}
                  {#if status.counterexample !== undefined}<WitnessView title={`${status.logicName} counterexample`} assignment={status.counterexample.assignment} results={[{ label: "Result", value: status.counterexample.result }]} rowIndex={status.counterexample.rowIndex} onShowRow={(rowIndex) => showSeparatorWitnessRow(status.selectionId, rowIndex)} onExplore={() => void exploreWitness(status.counterexample?.assignment ?? [], status.counterexample?.rowIndex ?? 0, status.selectionId, separatorResult?.separator?.formula ?? formula)} />{/if}
                {/each}
              {:else}
                <h3>{separatorResult.status === "candidateBudgetExhausted" ? "Candidate budget reached" : separatorResult.status === "semanticWorkBudgetExhausted" ? "Semantic-work budget reached" : "No separator within completed bounds"}</h3>
                <p>Largest complete size: {separatorResult.largestCompleteSize ?? separatorResult.maxSize ?? 0}.</p>
                {#if separatorResult.nextCandidateRows !== undefined}<p>The next candidate required a conservative charge of {separatorResult.nextCandidateRows.toLocaleString()} rows.</p>{/if}
              {/if}
            </div>
          {/if}
        </section>
        {/if}
      </div>
    {:else if activeTab === "logic"}
      <section class="panel" aria-labelledby="logic-lab-heading">
        <div class="panel-heading"><div><p class="eyebrow">Finite algebra</p><h2 id="logic-lab-heading">Logic Laboratory</h2></div>{#if logicLabPending}<span class="working">Updating exact properties…</span>{/if}</div>
        {#if logicLabError !== null}<div class="alert error" role="alert">{logicLabError}</div>{/if}
        {#if inspection !== null}
          <section class="logic-inspection" aria-labelledby="inspection-heading">
            <div class="section-heading"><div><h3 id="inspection-heading">{inspection.logic.name}</h3><p>{#if advancedMode}<code>{inspection.logic.logicId}</code> · {/if}designated: {inspection.logic.values.filter((value) => value.designated).map((value) => value.name).join(", ") || "none"}</p></div><div><span>false = {inspection.logic.values[inspection.falseValue]?.name}</span><span>true = {inspection.logic.values[inspection.trueValue]?.name}</span></div></div>
            <div class="subtabs" aria-label="Inspected matrix">{#each ["not", "and", "or", "implies", "iff"] as operator}<button type="button" aria-pressed={inspectionOperator === operator} class:active={inspectionOperator === operator} onclick={() => { inspectionOperator = operator as EditorOperator; }}>{operator.toUpperCase()}</button>{/each}</div>
            <div class="table-scroll inspection-table">
              {#if inspectionOperator === "not"}<table><thead><tr><th>Input</th><th>Result</th></tr></thead><tbody>{#each inspection.logic.values as value}<tr class:trace-cell={isInspectionFocus("not", value.id)}><th>{value.name}</th><td>{inspection.logic.values[inspection.not[value.id]]?.name}</td></tr>{/each}</tbody></table>
              {:else if matrixRows() !== null}<table><thead><tr><th>Left \ Right</th>{#each inspection.logic.values as value}<th>{value.name}</th>{/each}</tr></thead><tbody>{#each inspection.logic.values as row}<tr><th>{row.name}</th>{#each matrixRows()?.[row.id] ?? [] as result, column}<td class:trace-cell={isInspectionFocus(inspectionOperator, row.id, column)}>{inspection.logic.values[result]?.name}</td>{/each}</tr>{/each}</tbody></table>{/if}
            </div>
          </section>
        {/if}
        {#if algebra !== null}<AlgebraPanel analysis={algebra} onInspectCells={(cells) => void inspectPropertyCells(cells)} />{/if}
      </section>
    {:else if activeTab === "editor"}
      <MatrixEditor
        snapshot={editor}
        {logics}
        advanced={advancedMode}
        focusCoordinate={editorFocus}
        synthesizedCoordinates={synthesizedEditorCells}
        busy={editorBusy}
        errorMessage={editorError}
        workspaceDirty={workspaceChange.workspaceDirty}
        canUndo={editorHistory !== null && canUndo(editorHistory)}
        canRedo={editorHistory !== null && canRedo(editorHistory)}
        onNew={createEditor}
        onClone={cloneEditor}
        onMetadata={(id, name) => mutateEditor(() => editorSetMetadata(id, name))}
        onAddValue={addEditorValue}
        onRemoveValue={(key) => mutateEditor(() => editorRemoveValue(key))}
        onRenameValue={(key, name) => mutateEditor(() => editorRenameValue(key, name))}
        onReorderValue={(key, position) => mutateEditor(() => editorReorderValue(key, position))}
        onDesignated={(key, designated) => mutateEditor(() => editorSetDesignated(key, designated))}
        onConstant={(constant, key) => mutateEditor(() => editorSetConstant(constant, key))}
        onCell={(operator, row, column, output) => mutateEditor(() => editorSetCell(operator, row, column, output))}
        onClearOperator={clearEditorOperator}
        onOpenSynthesis={() => void selectTab("synthesis")}
        onUseCustom={useCustomLogic}
        onUndo={undoEditor}
        onRedo={redoEditor}
      />
    {:else if activeTab === "synthesis"}
      <SynthesisPanel
        snapshot={editor}
        estimate={synthesisEstimateResult}
        job={synthesisJob}
        candidate={synthesisCandidateResult}
        initialRequest={synthesisRequestState}
        searchedOperator={synthesisOperator}
        busy={synthesisBusy}
        errorMessage={synthesisError}
        advanced={advancedMode}
        onEstimate={estimateSynthesis}
        onStart={startSynthesis}
        onCancel={cancelSynthesisJob}
        onInspectCandidate={inspectSynthesisCandidate}
        onOpenCandidate={openSynthesisCandidate}
        onPinCandidate={pinSynthesisCandidate}
      />
      {#if pinnedCandidateSummaries.length > 0}
        <section class="panel" aria-labelledby="pinned-candidates-heading">
          <div class="panel-heading">
            <div><p class="eyebrow">Workspace library</p><h2 id="pinned-candidates-heading">Pinned candidates</h2></div>
            <span>{pinnedCandidateSummaries.length} saved with this workspace</span>
          </div>
          <ul class="compact-list">
            {#each pinnedCandidateSummaries as candidate}
              <li><strong>{candidate.label}</strong> · {candidate.valueCount} values · <code>{candidate.logicId}</code></li>
            {/each}
          </ul>
        </section>
      {/if}
    {:else if activeTab === "fuzzy"}
      <FuzzyLab
        familyOptions={orderedFuzzyFamilies()}
        {formula}
        availableVariables={parseResult?.variables ?? []}
        samples={fuzzySamples}
        initialRequest={fuzzyLastRequest}
        busy={fuzzyBusy}
        error={fuzzyError}
        onFormulaChange={fuzzyFormulaChanged}
        onRequestSamples={requestFuzzySamples}
        onExportCsv={() => exportCurrentFuzzySample()}
      />
    {/if}
  </div>
    </div>
  </div>

  <footer><span>By Luca Pezzullo - 2026</span><span>Local desktop session · no network required</span></footer>
</main>
