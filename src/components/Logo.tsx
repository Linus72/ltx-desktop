const TILE = "var(--color-accent)";
const GLYPH = "var(--color-accent-on)";

function MarkShapes() {
  return (
    <>
      <rect x="0" y="0" width="120" height="120" rx="27" fill={TILE} />
      <polygon points="24.88,27 38.88,27 38.88,79 54.99,79 62.77,93 24.88,93" fill={GLYPH} />
      <polygon points="56.8,76.09 78.63,41 95.12,41 64.58,90.09" fill={GLYPH} />
    </>
  );
}

export function LogoMark({ size = 24, className = "" }: { size?: number; className?: string }) {
  return (
    <svg viewBox="0 0 120 120" width={size} height={size} className={className} role="img" aria-label="LTX">
      <MarkShapes />
    </svg>
  );
}

export function LogoFull({ height = 22, className = "" }: { height?: number; className?: string }) {
  const text = "var(--color-primary)";
  return (
    <svg viewBox="0 0 334 120" height={height} width={(height * 334) / 120} className={className} role="img" aria-label="LTX">
      <MarkShapes />
      <polygon points="160,27 174,27 174,79 200,79 200,93 160,93" fill={text} />
      <polygon points="210,27 262,27 262,41 243,41 243,93 229,93 229,41 210,41" fill={text} />
      <polygon points="276,27 292.49,27 303.01,43.91 294.77,57.16" fill={text} />
      <polygon points="314.79,62.84 333.56,93 317.07,93 306.54,76.09" fill={text} />
      <polygon points="276,93 292.49,93 333.56,27 317.07,27" fill={TILE} />
    </svg>
  );
}
