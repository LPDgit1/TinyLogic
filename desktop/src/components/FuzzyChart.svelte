<script module lang="ts">
  export interface FuzzySampleExtremum {
    value: number;
    /** Variable-to-value assignment at which this sampled extremum occurs. */
    location: Readonly<Record<string, number>>;
  }

  /**
   * One batch response for one fuzzy family. Values are row-major when
   * yVariable is present: index = yIndex * resolution + xIndex.
   */
  export interface FuzzyChartSample {
    familyId: string;
    familyLabel: string;
    xVariable: string;
    yVariable: string | null;
    fixedAssignments: Readonly<Record<string, number>>;
    resolution: number;
    values: readonly number[];
    sampledMinimum: FuzzySampleExtremum;
    sampledMaximum: FuzzySampleExtremum;
  }
</script>

<script lang="ts">
  export let sample: FuzzyChartSample;

  let inspectedIndex = 0;

  $: resolution = normalizeResolution(sample.resolution);
  $: isTwoDimensional = sample.yVariable !== null;
  $: expectedValueCount = isTwoDimensional ? resolution * resolution : resolution;
  $: availableValueCount = Math.min(expectedValueCount, sample.values.length);
  $: maximumInspectableIndex = Math.max(0, availableValueCount - 1);
  $: if (inspectedIndex > maximumInspectableIndex) inspectedIndex = maximumInspectableIndex;
  $: curvePoints = isTwoDimensional ? "" : makeCurvePoints(sample.values, resolution);
  $: inspected = inspectSample(sample, resolution, inspectedIndex);
  $: fixedAssignmentSummary = formatAssignments(sample.fixedAssignments);
  $: sampleShapeValid = sample.values.length === expectedValueCount;

  function normalizeResolution(value: number): number {
    if (!Number.isFinite(value)) return 2;
    return Math.min(201, Math.max(2, Math.trunc(value)));
  }

  function clampUnit(value: number): number {
    return Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;
  }

  function makeCurvePoints(values: readonly number[], count: number): string {
    const width = 720;
    const height = 240;
    const denominator = Math.max(1, count - 1);
    return values
      .slice(0, count)
      .map((value, index) => {
        const x = (index / denominator) * width;
        const y = height - clampUnit(value) * height;
        return `${x.toFixed(2)},${y.toFixed(2)}`;
      })
      .join(" ");
  }

  function heatmap(
    node: HTMLCanvasElement,
    initialSample: FuzzyChartSample,
  ): { update: (nextSample: FuzzyChartSample) => void } {
    function draw(nextSample: FuzzyChartSample): void {
      const size = normalizeResolution(nextSample.resolution);
      node.width = size;
      node.height = size;
      const context = node.getContext("2d", { alpha: false });
      if (context === null) return;

      const image = context.createImageData(size, size);
      for (let yIndex = 0; yIndex < size; yIndex += 1) {
        const displayY = size - yIndex - 1;
        for (let xIndex = 0; xIndex < size; xIndex += 1) {
          const sourceIndex = yIndex * size + xIndex;
          const [red, green, blue] = heatColor(nextSample.values[sourceIndex] ?? 0);
          const pixelIndex = (displayY * size + xIndex) * 4;
          image.data[pixelIndex] = red;
          image.data[pixelIndex + 1] = green;
          image.data[pixelIndex + 2] = blue;
          image.data[pixelIndex + 3] = 255;
        }
      }
      context.putImageData(image, 0, 0);
    }

    draw(initialSample);
    return { update: draw };
  }

  function heatColor(value: number): [number, number, number] {
    const unit = clampUnit(value);
    // Dark blue -> cyan -> warm yellow. Textual values remain available below,
    // so colour is never the only carrier of information.
    if (unit < 0.5) {
      const offset = unit * 2;
      return [Math.round(20 + 25 * offset), Math.round(45 + 145 * offset), Math.round(105 + 65 * offset)];
    }
    const offset = (unit - 0.5) * 2;
    return [Math.round(45 + 210 * offset), Math.round(190 + 35 * offset), Math.round(170 - 120 * offset)];
  }

  function inspectCurve(event: PointerEvent): void {
    const target = event.currentTarget as SVGSVGElement;
    const bounds = target.getBoundingClientRect();
    if (bounds.width <= 0) return;
    const unitX = Math.min(1, Math.max(0, (event.clientX - bounds.left) / bounds.width));
    inspectedIndex = Math.round(unitX * maximumInspectableIndex);
  }

  function inspectHeatmap(event: PointerEvent): void {
    const target = event.currentTarget as HTMLCanvasElement;
    const bounds = target.getBoundingClientRect();
    if (bounds.width <= 0 || bounds.height <= 0) return;
    const xIndex = Math.min(
      resolution - 1,
      Math.max(0, Math.floor(((event.clientX - bounds.left) / bounds.width) * resolution)),
    );
    const displayY = Math.min(
      resolution - 1,
      Math.max(0, Math.floor(((event.clientY - bounds.top) / bounds.height) * resolution)),
    );
    const yIndex = resolution - displayY - 1;
    inspectedIndex = Math.min(maximumInspectableIndex, yIndex * resolution + xIndex);
  }

  function navigateChart(event: KeyboardEvent): void {
    if (event.key === "Home" || event.key === "End") {
      event.preventDefault();
      inspectedIndex = event.key === "Home" ? 0 : maximumInspectableIndex;
      return;
    }
    let delta = 0;
    if (event.key === "ArrowLeft") delta = -1;
    if (event.key === "ArrowRight") delta = 1;
    if (isTwoDimensional && event.key === "ArrowDown") delta = -resolution;
    if (isTwoDimensional && event.key === "ArrowUp") delta = resolution;
    if (delta === 0) return;
    event.preventDefault();
    inspectedIndex = Math.min(maximumInspectableIndex, Math.max(0, inspectedIndex + delta));
  }

  function inspectSample(
    current: FuzzyChartSample,
    size: number,
    index: number,
  ): { x: number; y: number | null; result: number | null } {
    const safeIndex = Math.min(Math.max(0, index), Math.max(0, current.values.length - 1));
    const denominator = Math.max(1, size - 1);
    const xIndex = current.yVariable === null ? safeIndex : safeIndex % size;
    const yIndex = current.yVariable === null ? null : Math.floor(safeIndex / size);
    const result = current.values[safeIndex];
    return {
      x: xIndex / denominator,
      y: yIndex === null ? null : yIndex / denominator,
      result: Number.isFinite(result) ? result : null,
    };
  }

  function formatAssignments(assignments: Readonly<Record<string, number>>): string {
    const entries = Object.entries(assignments);
    return entries.length === 0
      ? "None"
      : entries.map(([variable, value]) => `${variable} = ${formatValue(value)}`).join(", ");
  }

  function formatValue(value: number | null): string {
    return value === null || !Number.isFinite(value) ? "—" : value.toFixed(4).replace(/0+$/, "").replace(/\.$/, "");
  }
</script>

<article class="fuzzy-chart" aria-labelledby={`fuzzy-chart-${sample.familyId}`}>
  <header>
    <div>
      <p class="sampled-label">Sampled analysis</p>
      <h3 id={`fuzzy-chart-${sample.familyId}`}>{sample.familyLabel}</h3>
    </div>
    <span class="resolution">
      {isTwoDimensional
        ? `${resolution} × ${resolution}`
        : `${resolution} samples`}
    </span>
  </header>

  {#if !sampleShapeValid}
    <p class="shape-warning" role="alert">
      Expected {expectedValueCount.toLocaleString()} row-major values, received
      {sample.values.length.toLocaleString()}.
    </p>
  {/if}

  {#if isTwoDimensional}
    <div class="heatmap-layout">
      <span class="axis y-axis">{sample.yVariable}</span>
      <canvas
        class="heatmap"
        use:heatmap={sample}
        role="slider"
        tabindex="0"
        aria-label={`${sample.familyLabel} sampled heatmap. Use arrow keys or the sample index control to inspect values.`}
        aria-valuemin="0"
        aria-valuemax={maximumInspectableIndex}
        aria-valuenow={inspectedIndex}
        aria-valuetext={`${sample.xVariable} ${formatValue(inspected.x)}, ${sample.yVariable} ${formatValue(inspected.y)}, result ${formatValue(inspected.result)}`}
        onpointermove={inspectHeatmap}
        onkeydown={navigateChart}
      ></canvas>
      <span class="axis x-axis">{sample.xVariable}</span>
    </div>
  {:else}
    <div class="curve-layout">
      <span class="axis output-axis">result</span>
      <svg
        class="curve"
        viewBox="0 0 720 260"
        role="slider"
        tabindex="0"
        aria-label={`${sample.familyLabel} sampled curve. Use arrow keys or the sample index control to inspect values.`}
        aria-valuemin="0"
        aria-valuemax={maximumInspectableIndex}
        aria-valuenow={inspectedIndex}
        aria-valuetext={`${sample.xVariable} ${formatValue(inspected.x)}, result ${formatValue(inspected.result)}`}
        onpointermove={inspectCurve}
        onkeydown={navigateChart}
      >
        <line x1="0" y1="240" x2="720" y2="240" class="grid-line" />
        <line x1="0" y1="120" x2="720" y2="120" class="grid-line" />
        <line x1="0" y1="0" x2="720" y2="0" class="grid-line" />
        <polyline points={curvePoints} class="curve-line" />
      </svg>
      <span class="axis x-axis">{sample.xVariable}</span>
    </div>
  {/if}

  <label class="index-control">
    <span>Inspect sampled point {inspectedIndex + 1} of {Math.max(1, availableValueCount)}</span>
    <input
      type="range"
      min="0"
      max={maximumInspectableIndex}
      step="1"
      value={inspectedIndex}
      disabled={availableValueCount === 0}
      oninput={(event) => (inspectedIndex = Number((event.currentTarget as HTMLInputElement).value))}
    />
  </label>

  <dl class="sample-summary">
    <div><dt>Family</dt><dd>{sample.familyLabel}</dd></div>
    <div><dt>X variable</dt><dd>{sample.xVariable}</dd></div>
    {#if sample.yVariable !== null}<div><dt>Y variable</dt><dd>{sample.yVariable}</dd></div>{/if}
    <div><dt>Fixed assignments</dt><dd>{fixedAssignmentSummary}</dd></div>
    <div><dt>Resolution</dt><dd>{isTwoDimensional ? `${resolution} × ${resolution}` : resolution}</dd></div>
    <div>
      <dt>Sampled minimum</dt>
      <dd>{formatValue(sample.sampledMinimum.value)} at {formatAssignments(sample.sampledMinimum.location)}</dd>
    </div>
    <div>
      <dt>Sampled maximum</dt>
      <dd>{formatValue(sample.sampledMaximum.value)} at {formatAssignments(sample.sampledMaximum.location)}</dd>
    </div>
    <div class="current-point">
      <dt>Current sampled point</dt>
      <dd>
        {sample.xVariable} = {formatValue(inspected.x)}{sample.yVariable !== null
          ? `, ${sample.yVariable} = ${formatValue(inspected.y)}`
          : ""}; result = {formatValue(inspected.result)}
      </dd>
    </div>
  </dl>

  <p class="sampling-warning">
    Numerical sampling is exploratory and is not mathematical proof over the continuous domain [0,1].
  </p>
</article>

<style>
  .fuzzy-chart {
    display: grid;
    gap: 0.9rem;
    min-width: 0;
    padding: 1rem;
    border: 1px solid var(--border, #cad4df);
    border-radius: 0.85rem;
    background: var(--surface-raised, #fff);
  }

  header {
    display: flex;
    align-items: start;
    justify-content: space-between;
    gap: 1rem;
  }

  h3,
  p {
    margin: 0;
  }

  .sampled-label {
    color: var(--accent, #145e75);
    font-size: 0.74rem;
    font-weight: 800;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }

  .resolution {
    padding: 0.25rem 0.5rem;
    border-radius: 999px;
    background: var(--surface, #edf4f7);
    font-size: 0.78rem;
    white-space: nowrap;
  }

  .curve-layout,
  .heatmap-layout {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) auto;
    gap: 0.3rem 0.55rem;
    min-width: 0;
  }

  .curve,
  .heatmap {
    grid-column: 2;
    grid-row: 1;
    width: 100%;
    min-height: 15rem;
    border: 1px solid var(--border, #cad4df);
    border-radius: 0.4rem;
    background: #f8fafc;
  }

  .heatmap {
    max-height: 32rem;
    aspect-ratio: 1;
    image-rendering: pixelated;
    object-fit: contain;
    cursor: crosshair;
  }

  .curve {
    cursor: crosshair;
  }

  .curve:focus-visible,
  .heatmap:focus-visible {
    outline: 3px solid var(--focus, #e09b2d);
    outline-offset: 2px;
  }

  .grid-line {
    stroke: #d9e1e8;
    stroke-width: 1;
  }

  .curve-line {
    fill: none;
    stroke: var(--accent, #146b87);
    stroke-width: 4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .axis {
    color: var(--text-muted, #53616f);
    font-size: 0.77rem;
    font-weight: 700;
  }

  .y-axis,
  .output-axis {
    grid-column: 1;
    grid-row: 1;
    align-self: center;
    writing-mode: vertical-rl;
    transform: rotate(180deg);
  }

  .x-axis {
    grid-column: 2;
    grid-row: 2;
    justify-self: center;
  }

  .index-control {
    display: grid;
    gap: 0.35rem;
    color: var(--text-primary, #1a2733);
    font-size: 0.82rem;
    font-weight: 650;
  }

  .index-control input {
    width: 100%;
  }

  .sample-summary {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10.5rem, 1fr));
    gap: 0.65rem;
    margin: 0;
  }

  .sample-summary div {
    min-width: 0;
    padding: 0.55rem 0.65rem;
    border-radius: 0.45rem;
    background: var(--surface, #f1f5f7);
  }

  .sample-summary dt {
    color: var(--text-muted, #53616f);
    font-size: 0.72rem;
    font-weight: 700;
    text-transform: uppercase;
  }

  .sample-summary dd {
    margin: 0.15rem 0 0;
    overflow-wrap: anywhere;
    font-variant-numeric: tabular-nums;
  }

  .current-point {
    grid-column: 1 / -1;
  }

  .sampling-warning,
  .shape-warning {
    padding: 0.65rem 0.75rem;
    border-radius: 0.45rem;
    color: #563d08;
    background: #fff4d6;
    font-size: 0.82rem;
  }

  .shape-warning {
    color: #7a2424;
    background: #ffeded;
  }

  @media (max-width: 40rem) {
    .curve,
    .heatmap {
      min-height: 12rem;
    }
  }
</style>
