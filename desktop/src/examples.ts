export type LaboratoryExampleId =
  | "classical-excluded-middle"
  | "classical-modus-ponens"
  | "k3-excluded-middle"
  | "lp-paraconsistency"
  | "l3-implication"
  | "k3-lp-separator"
  | "evaluation-trace"
  | "clone-k3"
  | "break-associativity"
  | "synthesize-classical-and";

export interface LaboratoryExample {
  id: LaboratoryExampleId;
  title: string;
  description: string;
  destination: "Workbench" | "Compare" | "Matrix Editor" | "Synthesis";
}

export const LABORATORY_EXAMPLES: LaboratoryExample[] = [
  { id: "classical-excluded-middle", title: "Classical excluded middle", description: "Evaluate and validate p OR NOT p in classical semantics.", destination: "Workbench" },
  { id: "classical-modus-ponens", title: "Classical modus ponens", description: "Open the usual implication schema and run validity.", destination: "Workbench" },
  { id: "k3-excluded-middle", title: "K3 excluded-middle failure", description: "Load the deterministic K3 counterexample.", destination: "Workbench" },
  { id: "lp-paraconsistency", title: "LP contradiction / paraconsistency", description: "Inspect why explosion is not generally valid in LP.", destination: "Workbench" },
  { id: "l3-implication", title: "L3 implication", description: "Explore the Łukasiewicz three-valued implication table.", destination: "Workbench" },
  { id: "k3-lp-separator", title: "K3 vs LP separator", description: "Configure and run a bounded validity-separator search.", destination: "Compare" },
  { id: "evaluation-trace", title: "Evaluation Trace example", description: "Load a nontrivial K3 valuation and explain every operation.", destination: "Workbench" },
  { id: "clone-k3", title: "Clone and modify K3", description: "Create an unapplied stable-key draft from K3.", destination: "Matrix Editor" },
  { id: "break-associativity", title: "Break associativity", description: "Clone K3 and change one AND cell without changing active semantics.", destination: "Matrix Editor" },
  { id: "synthesize-classical-and", title: "Synthesize classical AND", description: "Clear classical AND and open the bounded constraint search.", destination: "Synthesis" },
];
