import { RefObject, useEffect, useId } from "react";
import { useTheme } from "./theme";

const NS = "http://www.w3.org/2000/svg";
/** The map is smooth, so a third of the resolution is plenty. */
const STEP = 3;

/**
 * Displacement map of a rounded slab of glass: flat in the middle, bending light more and
 * more towards the rim. Red moves pixels sideways, green up and down, 128 means "stay".
 */
function rimMap(w: number, h: number, radius: number, rim: number): string {
  const c = document.createElement("canvas");
  c.width = Math.max(1, Math.round(w / STEP));
  c.height = Math.max(1, Math.round(h / STEP));
  const ctx = c.getContext("2d");
  if (!ctx) return "";
  const img = ctx.createImageData(c.width, c.height);
  const r = Math.min(radius, w / 2, h / 2);
  for (let y = 0; y < c.height; y++) {
    for (let x = 0; x < c.width; x++) {
      const px = (x + 0.5) * STEP - w / 2;
      const py = (y + 0.5) * STEP - h / 2;
      const qx = Math.abs(px) - (w / 2 - r);
      const qy = Math.abs(py) - (h / 2 - r);
      const corner = Math.hypot(Math.max(qx, 0), Math.max(qy, 0));
      const depth = r - corner - Math.min(Math.max(qx, qy), 0); // distance from the rim
      let nx = 0, ny = 0;
      if (qx > 0 && qy > 0) { nx = (qx / corner) * Math.sign(px); ny = (qy / corner) * Math.sign(py); }
      else if (qx > qy) nx = Math.sign(px);
      else ny = Math.sign(py);
      const t = Math.min(1, Math.max(0, 1 - depth / rim));
      const bend = 1 - Math.sqrt(1 - t * t); // profile of a rounded edge
      const i = (y * c.width + x) * 4;
      img.data[i] = 128 - nx * bend * 127;
      img.data[i + 1] = 128 - ny * bend * 127;
      img.data[i + 2] = 128;
      img.data[i + 3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);
  return c.toDataURL();
}

function make(parent: Element, tag: string, attrs: Record<string, string>) {
  const el = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  parent.appendChild(el);
  return el;
}

/**
 * Real refraction for a few key surfaces. The map is only rebuilt when the element changes size;
 * after that it is a single GPU pass. Without it the element keeps its plain blurred glass.
 */
export function useLens(ref: RefObject<HTMLElement>, { rim = 26, strength = 70, blur = 5 } = {}) {
  const id = `lens${useId().replace(/[^a-z0-9]/gi, "")}`;
  const { lens } = useTheme();

  useEffect(() => {
    const el = ref.current;
    if (!el || !lens) return;
    const svg = document.createElementNS(NS, "svg");
    svg.setAttribute("aria-hidden", "true");
    svg.style.cssText = "position:absolute;width:0;height:0";
    document.body.appendChild(svg);
    let timer = 0;

    const build = () => {
      const { offsetWidth: w, offsetHeight: h } = el;
      if (!w || !h) return;
      const map = rimMap(w, h, parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0, rim);
      svg.replaceChildren();
      const f = make(svg, "filter", {
        id, x: "0", y: "0", width: String(w), height: String(h),
        filterUnits: "userSpaceOnUse", primitiveUnits: "userSpaceOnUse", "color-interpolation-filters": "sRGB",
      });
      make(f, "feGaussianBlur", { in: "SourceGraphic", stdDeviation: String(blur), result: "soft" });
      make(f, "feImage", { href: map, x: "0", y: "0", width: String(w), height: String(h), preserveAspectRatio: "none", result: "map" });
      make(f, "feDisplacementMap", { in: "soft", in2: "map", scale: String(strength), xChannelSelector: "R", yChannelSelector: "G" });
      el.style.backdropFilter = `url(#${id}) saturate(1.35)`;
    };
    build();
    const ro = new ResizeObserver(() => { clearTimeout(timer); timer = window.setTimeout(build, 120); });
    ro.observe(el);
    return () => { ro.disconnect(); clearTimeout(timer); svg.remove(); el.style.backdropFilter = ""; };
  }, [ref, id, lens, rim, strength, blur]);
}
