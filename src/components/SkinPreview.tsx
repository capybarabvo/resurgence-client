import { useEffect, useRef } from "react";

/** Very old skins fill the unused hat area with a solid color; the game ignores it, so do we. */
export function hasHat(img: HTMLImageElement): boolean {
  const c = document.createElement("canvas");
  c.width = c.height = 8;
  const ctx = c.getContext("2d", { willReadFrequently: true });
  if (!ctx) return false;
  ctx.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8);
  const { data } = ctx.getImageData(0, 0, 8, 8);
  for (let i = 3; i < data.length; i += 4) if (data[i] < 255) return true;
  return false;
}

/** Front view of a Minecraft skin, drawn pixel-perfect from the PNG. */
export default function SkinPreview({ src, slim, scale = 6 }: { src: string; slim: boolean; scale?: number }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const img = new Image();
    img.onload = () => {
      const c = ref.current;
      const ctx = c?.getContext("2d");
      if (!c || !ctx) return;
      ctx.imageSmoothingEnabled = false;
      ctx.clearRect(0, 0, c.width, c.height);
      const legacy = img.height === 32;
      const arm = slim ? 3 : 4;

      const draw = (sx: number, sy: number, sw: number, sh: number, dx: number, dy: number, flip = false) => {
        if (flip) {
          ctx.save();
          ctx.translate((dx + sw) * scale, 0);
          ctx.scale(-1, 1);
          ctx.drawImage(img, sx, sy, sw, sh, 0, dy * scale, sw * scale, sh * scale);
          ctx.restore();
        } else {
          ctx.drawImage(img, sx, sy, sw, sh, dx * scale, dy * scale, sw * scale, sh * scale);
        }
      };

      // base layer
      draw(8, 8, 8, 8, 4, 0); // head
      draw(20, 20, 8, 12, 4, 8); // body
      draw(44, 20, arm, 12, slim ? 1 : 0, 8); // right arm (left on screen)
      if (legacy) draw(44, 20, arm, 12, 12, 8, true);
      else draw(36, 52, arm, 12, 12, 8);
      draw(4, 20, 4, 12, 4, 20); // right leg
      if (legacy) draw(4, 20, 4, 12, 8, 20, true);
      else draw(20, 52, 4, 12, 8, 20);

      // outer layer (not present on old 64x32 skins)
      if (!legacy || hasHat(img)) draw(40, 8, 8, 8, 4, 0); // hat
      if (!legacy) {
        draw(20, 36, 8, 12, 4, 8); // jacket
        draw(44, 36, arm, 12, slim ? 1 : 0, 8);
        draw(52, 52, arm, 12, 12, 8);
        draw(4, 36, 4, 12, 4, 20);
        draw(4, 52, 4, 12, 8, 20);
      }
    };
    img.src = src;
  }, [src, slim, scale]);

  return <canvas ref={ref} width={16 * scale} height={32 * scale} className="skin-canvas" />;
}
