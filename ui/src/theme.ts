/**
 * Theme tokens are stored as bare HSL triples ("220 13% 21%"). CSS can consume
 * them directly through hsl(var(--token)), but canvas renderers (ECharts,
 * Cytoscape) cannot resolve var() inside a colour string, so they are handed
 * the converted rgb()/rgba() form instead.
 */
export function hslVar(name: string, alpha?: number): string {
  if (typeof window === "undefined") return "currentColor";
  const triple = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  if (!triple) return "currentColor";
  return alpha === undefined ? "hsl(" + triple + ")" : "hsl(" + triple + " / " + alpha + ")";
}

function readTriple(name: string): [number, number, number] | null {
  if (typeof window === "undefined") return null;
  const raw = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const match = raw.match(/^(-?[\d.]+)\s+([\d.]+)%\s+([\d.]+)%$/);
  if (!match) return null;
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

function hslToRgb(hue: number, saturation: number, lightness: number): [number, number, number] {
  const h = ((hue % 360) + 360) % 360;
  const s = saturation / 100;
  const l = lightness / 100;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  let rgb: [number, number, number];
  if (h < 60) rgb = [c, x, 0];
  else if (h < 120) rgb = [x, c, 0];
  else if (h < 180) rgb = [0, c, x];
  else if (h < 240) rgb = [0, x, c];
  else if (h < 300) rgb = [x, 0, c];
  else rgb = [c, 0, x];
  return [
    Math.round((rgb[0] + m) * 255),
    Math.round((rgb[1] + m) * 255),
    Math.round((rgb[2] + m) * 255),
  ];
}

/** A concrete colour for canvas renderers, resolved from the active theme. */
export function tokenColor(name: string, alpha = 1): string {
  const triple = readTriple(name);
  if (!triple) return alpha >= 1 ? "rgb(128,128,128)" : "rgba(128,128,128," + alpha + ")";
  const [r, g, b] = hslToRgb(triple[0], triple[1], triple[2]);
  return alpha >= 1 ? "rgb(" + r + "," + g + "," + b + ")" : "rgba(" + r + "," + g + "," + b + "," + alpha + ")";
}

export interface ChartTheme {
  axis: string;
  grid: string;
  text: string;
  primary: string;
  accent: string;
  success: string;
  warning: string;
  danger: string;
  surface: string;
  muted: string;
}

/** Palette for charts, resolved from the active theme. */
export function chartTheme(): ChartTheme {
  return {
    axis: tokenColor("--muted"),
    grid: tokenColor("--line"),
    text: tokenColor("--ink"),
    primary: tokenColor("--primary"),
    accent: tokenColor("--accent"),
    success: tokenColor("--success"),
    warning: tokenColor("--warning"),
    danger: tokenColor("--danger"),
    surface: tokenColor("--raised"),
    muted: tokenColor("--muted"),
  };
}

/** Categorical series colours taken from the active theme. */
export function seriesColors(): string[] {
  return [
    tokenColor("--primary"),
    tokenColor("--accent"),
    tokenColor("--success"),
    tokenColor("--warning"),
    tokenColor("--danger"),
    tokenColor("--muted"),
  ];
}