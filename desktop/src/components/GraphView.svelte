<script lang="ts">
  import type { AstGraphDto, AstNodeDto, DagGraphDto, DagNodeDto } from "../types";

  export let graph: AstGraphDto | DagGraphDto;
  export let title: string;
  export let markerId: string;
  export let advanced = false;

  type AnyNode = AstNodeDto | DagNodeDto;
  interface Position {
    x: number;
    y: number;
  }
  interface Edge {
    from: number;
    to: number;
  }

  $: layout = depthLayout(graph);
  $: positions = layout.positions;
  $: edges = graph.nodes.flatMap((node) =>
    references(node).map((to) => ({ from: node.id, to })),
  );
  $: width = layout.width;
  $: height = layout.height;

  function depthLayout(value: AstGraphDto | DagGraphDto): {
    positions: Map<number, Position>;
    width: number;
    height: number;
  } {
    const nodesById = new Map(value.nodes.map((node) => [node.id, node]));
    const depths = new Map<number, number>([[value.root, 0]]);
    const pending = [value.root];
    while (pending.length > 0) {
      const id = pending.shift()!;
      const node = nodesById.get(id);
      if (node === undefined) continue;
      const nextDepth = (depths.get(id) ?? 0) + 1;
      for (const reference of references(node)) {
        if ((depths.get(reference) ?? -1) < nextDepth) {
          depths.set(reference, nextDepth);
          pending.push(reference);
        }
      }
    }

    const maximumDepth = Math.max(0, ...depths.values());
    const layers = Array.from({ length: maximumDepth + 1 }, () => [] as number[]);
    for (const node of value.nodes) layers[depths.get(node.id) ?? 0].push(node.id);
    const widestLayer = Math.max(1, ...layers.map((layer) => layer.length));
    const width = Math.max(420, widestLayer * 190 + 20);
    const positions = new Map<number, Position>();
    for (const [depth, layer] of layers.entries()) {
      const spacing = width / (layer.length + 1);
      for (const [index, id] of layer.entries()) {
        positions.set(id, { x: spacing * (index + 1), y: 65 + depth * 115 });
      }
    }
    return { positions, width, height: Math.max(170, (maximumDepth + 1) * 115 + 25) };
  }

  function references(node: AnyNode): number[] {
    return "children" in node ? node.children : node.inputs;
  }

  function position(id: number): Position {
    return positions.get(id) ?? { x: 0, y: 0 };
  }

  function registerLabel(node: AnyNode): string {
    return "resultRegister" in node ? ` · r${node.resultRegister}` : "";
  }
</script>

<figure class="graph-frame">
  <figcaption>{title}</figcaption>
  {#if graph.nodes.length === 0}
    <p class="muted">No graph nodes.</p>
  {:else}
    <div class="graph-scroll">
      <svg
        viewBox={`0 0 ${width} ${height}`}
        role="img"
        aria-label={`${title}, ${graph.nodes.length} nodes`}
      >
        <defs>
          <marker
            id={markerId}
            viewBox="0 0 10 10"
            refX="9"
            refY="5"
            markerWidth="6"
            markerHeight="6"
            orient="auto-start-reverse"
          >
            <path d="M 0 0 L 10 5 L 0 10 z" class="arrow-head" />
          </marker>
        </defs>
        {#each edges as edge}
          <line
            x1={position(edge.from).x}
            y1={position(edge.from).y + 26}
            x2={position(edge.to).x}
            y2={position(edge.to).y - 26}
            marker-end={`url(#${markerId})`}
          />
        {/each}
        {#each graph.nodes as node}
          <g transform={`translate(${position(node.id).x}, ${position(node.id).y})`}>
            <rect
              x="-72"
              y="-25"
              width="144"
              height="50"
              rx="7"
              class:root-node={node.id === graph.root}
            />
            <text text-anchor="middle" y="-3">{node.label}</text>
            {#if advanced}
              <text text-anchor="middle" y="14" class="node-meta">
                #{node.id}{registerLabel(node)}
              </text>
            {/if}
          </g>
        {/each}
      </svg>
    </div>
  {/if}
</figure>

<style>
  .graph-frame {
    min-width: 0;
    margin: 0;
  }

  figcaption {
    margin-bottom: 0.55rem;
    font-weight: 700;
  }

  .graph-scroll {
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 0.55rem;
    background: var(--surface-raised);
  }

  svg {
    display: block;
    min-width: 42rem;
    width: 100%;
    min-height: 12rem;
  }

  line {
    stroke: var(--graph-edge);
    stroke-width: 1.5;
  }

  .arrow-head {
    fill: var(--graph-edge);
  }

  rect {
    fill: var(--surface);
    stroke: var(--border-strong);
    stroke-width: 1.5;
  }

  rect.root-node {
    stroke: var(--accent);
    stroke-width: 2.5;
  }

  text {
    fill: var(--text);
    font: 600 13px ui-monospace, SFMono-Regular, Consolas, monospace;
  }

  .node-meta {
    fill: var(--text-muted);
    font-size: 10px;
    font-weight: 500;
  }
</style>
