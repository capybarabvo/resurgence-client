import { memo } from "react";

const COLS = 48;

/** Deterministic blocky ridge: original art, no Mojang assets. One path, so it costs one draw. */
function ridge(phase: number, base: number, swing: number, block: number) {
  let d = "M0 400";
  for (let i = 0; i < COLS * (40 / block); i++) {
    // Overlapping waves give hills and valleys; rounding turns them into blocks.
    const x = (i * block) / 40;
    const h = base + swing * (0.6 * Math.sin(x * 0.21 + phase) + 0.3 * Math.sin(x * 0.53 + phase * 2) + 0.2 * Math.sin(x * 1.7 + phase * 5));
    d += `V${400 - Math.max(1, Math.round(h)) * block}H${(i + 1) * block}`;
  }
  return `${d}V400Z`;
}

const FAR = ridge(4.2, 13, 5, 20);
const MID = ridge(1.1, 7, 4, 24);
const NEAR = ridge(5.6, 2.4, 1.9, 40);

/** The landscape behind the glass. It never moves, so the window has nothing to repaint. */
export default memo(function Scene() {
  return (
    <div className="scene" aria-hidden="true">
      <div className="sun" />
      <svg className="horizon" viewBox={`0 0 ${COLS * 40} 400`} preserveAspectRatio="xMidYMax slice">
        <path className="far" d={FAR} />
        <path className="mid" d={MID} />
        <path className="near" d={NEAR} />
      </svg>
    </div>
  );
});
