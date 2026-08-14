import type { EditorCoordinateSpace, EditorOperator, EditorValueKey } from "./ui-state";

export interface SourceSpanDto {
  start: number;
  end: number;
}

export interface MatrixCoordinateDto {
  coordinateSpace: EditorCoordinateSpace;
  operator: EditorOperator;
  row: EditorValueKey;
  column?: EditorValueKey;
  flatIndex?: number;
}

export interface CommandErrorDto {
  code: string;
  message: string;
  span?: SourceSpanDto;
  formulaSide?: "left" | "right";
  operator?: string;
  matrix?: MatrixCoordinateDto;
  requiredRows?: number;
  maximumRows?: number;
}

export interface TruthValueDto {
  id: number;
  name: string;
  designated: boolean;
}

export interface LogicSummaryDto {
  selectionId: string;
  logicId: string;
  name: string;
  valueCount: number;
  values: TruthValueDto[];
  boolean: boolean;
  custom: boolean;
}

export interface OperatorCountsDto {
  constants: number;
  variables: number;
  not: number;
  and: number;
  or: number;
  implies: number;
  iff: number;
}

export interface FormulaInfoDto {
  variables: string[];
  astNodeCount: number;
  astDepth: number;
  dagNodeCount: number;
  compiledInstructionCount: number;
  registerCount: number;
  operatorCounts: OperatorCountsDto;
  sharedSubexpressionSavings: number;
}

export interface ParseFormulaDto {
  canonicalSource: string;
  variables: string[];
  info: FormulaInfoDto;
}

export interface AssignmentValueDto {
  variable: string;
  value: TruthValueDto;
}

export interface EvaluationDto {
  logic: LogicSummaryDto;
  canonicalSource: string;
  assignment: AssignmentValueDto[];
  result: TruthValueDto;
}

export interface TraceInputDto {
  register: number;
  value: TruthValueDto;
}

export interface EvaluationTraceStepDto {
  instructionIndex: number;
  operation: EditorOperator | "constant" | "variable";
  sourceLabel: string;
  destinationRegister: number;
  inputs: TraceInputDto[];
  result: TruthValueDto;
  matrix?: MatrixCoordinateDto;
}

export interface EvaluationTraceDto {
  logic: LogicSummaryDto;
  canonicalSource: string;
  assignment: AssignmentValueDto[];
  steps: EvaluationTraceStepDto[];
  result: TruthValueDto;
}

export interface ValidityWitnessDto {
  rowIndex: number;
  assignment: AssignmentValueDto[];
  result: TruthValueDto;
}

export interface ValidityDto {
  logic: LogicSummaryDto;
  canonicalSource: string;
  variables: string[];
  totalRows: number;
  valid: boolean;
  counterexample?: ValidityWitnessDto;
}

export interface EquivalenceWitnessDto {
  rowIndex: number;
  assignment: AssignmentValueDto[];
  left: TruthValueDto;
  right: TruthValueDto;
}

export interface EquivalenceDto {
  logic: LogicSummaryDto;
  variables: string[];
  totalRows: number;
  equivalent: boolean;
  witness?: EquivalenceWitnessDto;
}

export interface TruthTableRowDto {
  rowIndex: number;
  assignment: AssignmentValueDto[];
  result: TruthValueDto;
}

export interface TruthTablePageDto {
  logic: LogicSummaryDto;
  canonicalSource: string;
  variables: string[];
  totalRows: number;
  start: number;
  end: number;
  truncated: boolean;
  rows: TruthTableRowDto[];
}

export interface AstNodeDto {
  id: number;
  kind: string;
  label: string;
  children: number[];
}

export interface AstGraphDto {
  root: number;
  nodes: AstNodeDto[];
}

export interface DagNodeDto {
  id: number;
  kind: string;
  label: string;
  inputs: number[];
  resultRegister: number;
}

export interface DagGraphDto {
  root: number;
  resultRegister: number;
  nodes: DagNodeDto[];
}

export interface FormulaStructureDto {
  canonicalSource: string;
  info: FormulaInfoDto;
  ast: AstGraphDto;
  dag: DagGraphDto;
}

export interface ValueFrequencyDto {
  value: TruthValueDto;
  rows: number;
}

export interface LogicFormulaAnalysisDto {
  status: "complete" | "exhaustiveBudgetExceeded";
  validity?: ValidityDto;
  counterexampleRow?: number;
  designatedRows?: number;
  rawDistribution?: ValueFrequencyDto[];
  requiredRows?: number;
  maximumRows?: number;
}

export interface LogicComparisonDto {
  logic: LogicSummaryDto;
  totalAssignments: number;
  analysis: LogicFormulaAnalysisDto;
}

export interface CompareLogicsDto {
  canonicalSource: string;
  variables: string[];
  comparisons: LogicComparisonDto[];
}

export interface LogicDiffValueDto {
  first: number;
  second: number;
  firstLabel: string;
  secondLabel: string;
  labelDiffers: boolean;
  firstDesignated: boolean;
  secondDesignated: boolean;
}

export interface LogicDiffConstantDto {
  first: number;
  mappedFirst: number;
  second: number;
  differs: boolean;
}

export interface LogicDiffCellDto {
  firstRow: number;
  firstColumn: number | null;
  secondRow: number;
  secondColumn: number | null;
  firstOutput: number;
  mappedFirstOutput: number;
  secondOutput: number;
}

export interface LogicDiffOperatorDto {
  operator: EditorOperator;
  differingCellCount: number;
  differingCells: LogicDiffCellDto[];
}

export interface LogicDiffDto {
  first: LogicSummaryDto;
  second: LogicSummaryDto;
  idsDiffer: boolean;
  namesDiffer: boolean;
  valueCountsDiffer: boolean;
  alignmentStatus: "aligned" | "unaligned";
  mappingSource?: "sharedEditorIdentity" | "explicit" | "certifiedIsomorphism" | "knownCorrespondence";
  mapping: number[];
  values: LogicDiffValueDto[];
  falseConstant?: LogicDiffConstantDto;
  trueConstant?: LogicDiffConstantDto;
  operators: LogicDiffOperatorDto[];
  unalignedReason?: string;
}

export interface LogicInspectionDto {
  logic: LogicSummaryDto;
  falseValue: number;
  trueValue: number;
  not: number[];
  and: number[][];
  or: number[][];
  implies: number[][];
  iff: number[][];
}

export interface PropertyResultDto<W> {
  holds: boolean;
  witness?: W;
}

export interface CommutativityWitnessDto {
  a: number;
  b: number;
  aOpB: number;
  bOpA: number;
}

export interface AssociativityWitnessDto {
  a: number;
  b: number;
  c: number;
  aOpB: number;
  leftResult: number;
  bOpC: number;
  rightResult: number;
}

export interface IdempotenceWitnessDto {
  value: number;
  result: number;
}

export interface ElementRejectionDto {
  candidate: number;
  side: "left" | "right";
  argument: number;
  result: number;
  expected: number;
}

export interface ElementPropertyDto {
  elements: number[];
  rejections: ElementRejectionDto[];
}

export interface ElementAnalysisDto {
  left: ElementPropertyDto;
  right: ElementPropertyDto;
  twoSided: ElementPropertyDto;
}

export interface BinaryOperationAnalysisDto {
  operator: Exclude<EditorOperator, "not">;
  commutativity: PropertyResultDto<CommutativityWitnessDto>;
  associativity: PropertyResultDto<AssociativityWitnessDto>;
  idempotence: PropertyResultDto<IdempotenceWitnessDto>;
  identities: ElementAnalysisDto;
  absorbingElements: ElementAnalysisDto;
}

export interface DistributivityWitnessDto {
  outer: Exclude<EditorOperator, "not">;
  inner: Exclude<EditorOperator, "not">;
  orientation: "left" | "right";
  a: number;
  b: number;
  c: number;
  innerResult: number;
  leftResult: number;
  firstBranch: number;
  secondBranch: number;
  rightResult: number;
}

export interface DistributivityAnalysisDto {
  andOverOrLeft: PropertyResultDto<DistributivityWitnessDto>;
  andOverOrRight: PropertyResultDto<DistributivityWitnessDto>;
  orOverAndLeft: PropertyResultDto<DistributivityWitnessDto>;
  orOverAndRight: PropertyResultDto<DistributivityWitnessDto>;
}

export interface AbsorptionWitnessDto {
  outer: Exclude<EditorOperator, "not">;
  inner: Exclude<EditorOperator, "not">;
  a: number;
  b: number;
  innerResult: number;
  result: number;
  expected: number;
}

export interface AbsorptionAnalysisDto {
  andAbsorbsOr: PropertyResultDto<AbsorptionWitnessDto>;
  orAbsorbsAnd: PropertyResultDto<AbsorptionWitnessDto>;
}

export interface RelationshipAnalysisDto {
  distributivity: DistributivityAnalysisDto;
  absorption: AbsorptionAnalysisDto;
}

export interface InvolutionWitnessDto {
  value: number;
  negated: number;
  doubleNegated: number;
}

export interface DeMorganWitnessDto {
  law: "and" | "or";
  a: number;
  b: number;
  combined: number;
  leftResult: number;
  notA: number;
  notB: number;
  rightResult: number;
}

export interface NegationAnalysisDto {
  involution: PropertyResultDto<InvolutionWitnessDto>;
  fixedPoints: number[];
  deMorganAnd: PropertyResultDto<DeMorganWitnessDto>;
  deMorganOr: PropertyResultDto<DeMorganWitnessDto>;
}

export interface ExcludedMiddleWitnessDto {
  value: number;
  negated: number;
  result: number;
}

export interface NonContradictionWitnessDto {
  value: number;
  negated: number;
  contradiction: number;
  result: number;
}

export interface DoubleNegationWitnessDto {
  direction: "introduction" | "elimination";
  value: number;
  negated: number;
  doubleNegated: number;
  implication: number;
}

export interface DoubleNegationAnalysisDto {
  introduction: PropertyResultDto<DoubleNegationWitnessDto>;
  elimination: PropertyResultDto<DoubleNegationWitnessDto>;
}

export interface ModusPonensWitnessDto {
  antecedent: number;
  consequent: number;
  implication: number;
}

export interface ContrapositionWitnessDto {
  antecedent: number;
  consequent: number;
  implication: number;
  notConsequent: number;
  notAntecedent: number;
  contrapositive: number;
}

export interface ExplosionWitnessDto {
  contradictionValue: number;
  negatedContradictionValue: number;
  conclusion: number;
}

export interface SemanticLawAnalysisDto {
  excludedMiddle: PropertyResultDto<ExcludedMiddleWitnessDto>;
  nonContradiction: PropertyResultDto<NonContradictionWitnessDto>;
  doubleNegation: DoubleNegationAnalysisDto;
  modusPonens: PropertyResultDto<ModusPonensWitnessDto>;
  contraposition: PropertyResultDto<ContrapositionWitnessDto>;
  explosion: PropertyResultDto<ExplosionWitnessDto>;
}

export interface AlgebraAnalysisDto {
  logic: LogicSummaryDto;
  binaryOperations: BinaryOperationAnalysisDto[];
  relationships: RelationshipAnalysisDto;
  negation: NegationAnalysisDto;
  semanticLaws: SemanticLawAnalysisDto;
}

export interface SeparatorOptionsDto {
  variableCount: number;
  maxFormulaSize: number;
  candidateBudget: number;
  maxExhaustiveRows: number;
  maxSemanticRows: number;
}

export interface SeparatorLogicStatusDto {
  selectionId: string;
  logicId: string;
  logicName: string;
  valid: boolean;
  counterexample?: ValidityWitnessDto;
}

export interface SeparatorFoundDto {
  formula: string;
  size: number;
  logicA: SeparatorLogicStatusDto;
  logicB: SeparatorLogicStatusDto;
}

export interface SeparatorResultDto {
  status:
    | "found"
    | "noSeparatorWithinBounds"
    | "candidateBudgetExhausted"
    | "semanticWorkBudgetExhausted";
  candidatesChecked: number;
  budget: number;
  semanticRowsCharged: number;
  semanticRowBudget: number;
  nextCandidateRows?: number;
  maxSize?: number;
  largestCompleteSize?: number;
  separator?: SeparatorFoundDto;
}

export interface EditorValueDto {
  key: EditorValueKey;
  name: string;
  designated: boolean;
}

export interface EditorUnaryCellDto {
  row: EditorValueKey;
  output: EditorValueKey | null;
}

export interface EditorBinaryCellDto {
  row: EditorValueKey;
  column: EditorValueKey;
  output: EditorValueKey | null;
}

export interface EditorMatricesDto {
  not: EditorUnaryCellDto[];
  and: EditorBinaryCellDto[];
  or: EditorBinaryCellDto[];
  implies: EditorBinaryCellDto[];
  iff: EditorBinaryCellDto[];
}

export interface EditorValidationDto {
  valid: boolean;
  error?: CommandErrorDto;
}

export interface EditorSnapshotDto {
  id: string;
  name: string;
  values: EditorValueDto[];
  nextValueKey: number;
  falseValue: EditorValueKey | null;
  trueValue: EditorValueKey | null;
  matrices: EditorMatricesDto;
  validation: EditorValidationDto;
  draftRevision: number;
  activeRevision?: number;
  applyState: "neverApplied" | "applied" | "unappliedChanges";
  compiledCustom?: LogicSummaryDto;
}

export interface EditorAddValueDto {
  key: EditorValueKey;
  snapshot: EditorSnapshotDto;
}

export interface SynthesisRequestDto {
  operator: EditorOperator;
  commutative: boolean;
  associative: boolean;
  idempotent: boolean;
  involutive: boolean;
  twoSidedIdentity: EditorValueKey | null;
  twoSidedAbsorber: EditorValueKey | null;
  requiredFixedPoints: EditorValueKey[];
  forbiddenFixedPoints: EditorValueKey[];
  andDistributesOverOr: boolean;
  orDistributesOverAnd: boolean;
  absorption: boolean;
  deMorganAnd: boolean;
  deMorganOr: boolean;
  excludedMiddle: boolean;
  nonContradiction: boolean;
  modusPonens: boolean;
  contraposition: boolean;
  explosion: boolean;
  maxSearchNodes: number;
  maxSemanticRows: number;
  maxStoredCandidates: number;
  maxNaivePossibilities: number;
}

export interface SynthesisEstimateDto {
  unknownCellCount: number;
  immediatelyFixedCells: number;
  independentUnknownCount: number;
  naivePossibilities: number;
  effectivePossibilities: number;
  configuredNodeBudget: number;
}

export interface SynthesisProgressDto {
  partialNodesVisited: number;
  currentDepth: number;
  completedCandidates: number;
  prunedNodes: number;
  rawSolutions: number;
  isomorphicDuplicates: number;
  uniqueClasses: number;
  semanticRowsCharged: number;
  pruneCountByConstraint: Record<string, number>;
}

export interface WorkBudgetExhaustionDto {
  resource: string;
  consumed: number;
  requested: number;
  limit: number;
}

export interface SynthesisStartDto {
  jobId: number;
  estimate: SynthesisEstimateDto;
}

export interface SynthesisJobDto {
  jobId: number;
  status: "running" | "complete" | "workBudgetExhausted" | "cancelled" | "failed";
  cancellationRequested: boolean;
  progress: SynthesisProgressDto;
  candidateCount: number;
  exhaustion?: WorkBudgetExhaustionDto;
  error?: CommandErrorDto;
}

export interface KnownLogicMatchDto {
  logicId: string;
  logicName: string;
  mapping: number[];
}

export interface SynthesisCandidateDto {
  index: number;
  logic: LogicSummaryDto;
  canonicalFingerprint: string;
  knownLogic?: KnownLogicMatchDto;
  inspection: LogicInspectionDto;
  analysis: AlgebraAnalysisDto;
  baseDiff?: LogicDiffDto;
  baseAnalysis?: AlgebraAnalysisDto;
}

export interface FuzzyFamilyDto {
  id: string;
  label: string;
  description: string;
  not: string;
  and: string;
  or: string;
  implies: string;
  iff: string;
}

export interface FuzzyAssignmentDto {
  variable: string;
  value: number;
}

export interface FuzzyEvaluationDto {
  family: FuzzyFamilyDto;
  canonicalSource: string;
  assignment: FuzzyAssignmentDto[];
  result: number;
}

export interface FuzzyTraceInputDto {
  register: number;
  value: number;
}

export interface FuzzyTraceStepDto {
  instructionIndex: number;
  operation: EditorOperator | "constant" | "variable";
  sourceLabel: string;
  destinationRegister: number;
  inputs: FuzzyTraceInputDto[];
  result: number;
  definition: string;
}

export interface FuzzyTraceDto {
  family: FuzzyFamilyDto;
  canonicalSource: string;
  assignment: FuzzyAssignmentDto[];
  steps: FuzzyTraceStepDto[];
  result: number;
}

export interface FuzzySampleExtremumDto {
  value: number;
  location: Record<string, number>;
}

export interface FuzzySampleDto {
  familyId: string;
  familyLabel: string;
  xVariable: string;
  yVariable: string | null;
  fixedAssignments: Record<string, number>;
  resolution: number;
  values: number[];
  sampledMinimum: FuzzySampleExtremumDto;
  sampledMaximum: FuzzySampleExtremumDto;
}

export interface WorkspaceAssignmentDto {
  variable: string;
  value: number;
}

export interface WorkspaceOrientationDto {
  majorSection: string;
  workbenchTool: string;
  matrixOperator: string;
  advancedMode: boolean;
}

export interface PortableEditorDto {
  id: string;
  name: string;
  values: EditorValueDto[];
  nextValueKey: number;
  falseValue: EditorValueKey | null;
  trueValue: EditorValueKey | null;
  matrices: EditorMatricesDto;
}

export interface PinnedCandidateDto {
  id: string;
  label: string;
  logic: PortableEditorDto;
}

export interface PinnedCandidateSummaryDto {
  id: string;
  label: string;
  logicId: string;
  logicName: string;
  valueCount: number;
}

export interface SynthesisAuthoringDto {
  request: SynthesisRequestDto;
  selectedBase: string | null;
}

export interface FuzzySampleConfigDto {
  varyingVariables: string[];
  fixedAssignments: FuzzyAssignmentDto[];
  resolutionX: number;
  resolutionY: number | null;
}

export interface FuzzyAuthoringDto {
  familyId: string;
  assignments: FuzzyAssignmentDto[];
  sample: FuzzySampleConfigDto;
}

export interface WorkspaceAuthoringDto {
  primaryFormula: string;
  comparisonFormula: string;
  selectedSemantics: string;
  assignments: WorkspaceAssignmentDto[];
  orientation: WorkspaceOrientationDto;
  synthesis: SynthesisAuthoringDto;
  pinnedCandidates: PinnedCandidateDto[];
  fuzzy: FuzzyAuthoringDto;
}

export interface WorkspaceDocumentDto {
  path?: string;
  authoring: WorkspaceAuthoringDto;
  editor: EditorSnapshotDto;
  pinnedCandidates: PinnedCandidateSummaryDto[];
}

export interface FileWriteDto {
  path: string;
  bytesWritten: number;
}

export interface TruthTableCsvExportDto extends FileWriteDto {
  totalRows: number;
  exportedRows: number;
  truncated: boolean;
}

export interface TruthTableCsvPlanDto {
  logic: LogicSummaryDto;
  canonicalSource: string;
  variables: string[];
  totalRows: number;
  rowLimit: number;
  exportedRows: number;
  truncated: boolean;
}

export interface FuzzyCsvExportDto extends FileWriteDto {
  dimensions: number;
  exportedRows: number;
}

export type FileDialogKind = "workspace" | "logic" | "markdown" | "csv";
