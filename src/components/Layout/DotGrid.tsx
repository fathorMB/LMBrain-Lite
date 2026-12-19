import { useEffect, useRef } from "react";
import { useGpuReduced } from "../Viz/gpu";
import { useMotion } from "../Viz/motion";

/**
 * Slow-drifting dot grid behind the app. Dots near the cursor brighten to cyan
 * and a diamond connects the nearest ring. It does not move with motion off
 * (the "Background motion" setting, or `prefers-reduced-motion`), and it is
 * not there when the operator reduces the GPU use (#89).
 */
export function DotGrid() {
  const enabled = !useGpuReduced();
  const ref = useRef<HTMLCanvasElement | null>(null);
  const reduce = !useMotion().enabled;

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas || !enabled) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const dpr = window.devicePixelRatio || 1;
    let w = 0;
    let h = 0;
    let mx = -1e4;
    let my = -1e4;
    let t = 0;
    let frame = 0;
    let disposed = false;

    const resize = () => {
      w = canvas.width = window.innerWidth * dpr;
      h = canvas.height = window.innerHeight * dpr;
    };
    const move = (e: MouseEvent) => {
      mx = e.clientX * dpr;
      my = e.clientY * dpr;
    };
    const leave = () => {
      mx = -1e4;
      my = -1e4;
    };
    // A new size clears the canvas. Without motion, no frame draws it again.
    const onResize = () => {
      resize();
      if (reduce) draw();
    };
    window.addEventListener("resize", onResize);
    window.addEventListener("mousemove", move);
    document.addEventListener("mouseleave", leave);
    resize();
    const step = 34 * dpr;

    const draw = () => {
      if (disposed) return;
      ctx.clearRect(0, 0, w, h);
      const ox = (t * 0.12) % step;
      const oy = (t * 0.07) % step;
      for (let y = -step; y < h + step; y += step) {
        for (let x = -step; x < w + step; x += step) {
          const px = x + ox;
          const py = y + oy;
          const d = Math.hypot(px - mx, py - my) / dpr;
          const near = Math.max(0, 1 - d / 180);
          const wave = 0.5 + 0.5 * Math.sin((px + py) / (220 * dpr) + t / 900);
          const a = 0.05 + wave * 0.05 + near * 0.55;
          const r = (0.9 + near * 1.6) * dpr;
          ctx.fillStyle = near > 0.05 ? `rgba(34,211,238,${a})` : `rgba(128,168,196,${a})`;
          ctx.beginPath();
          ctx.arc(px, py, r, 0, 6.283);
          ctx.fill();
        }
      }
      if (mx > -1e3) {
        ctx.strokeStyle = "rgba(34,211,238,.10)";
        ctx.lineWidth = dpr;
        const gx = Math.round((mx - ox) / step) * step + ox;
        const gy = Math.round((my - oy) / step) * step + oy;
        ctx.beginPath();
        ctx.moveTo(gx - step, gy);
        ctx.lineTo(gx, gy - step);
        ctx.lineTo(gx + step, gy);
        ctx.lineTo(gx, gy + step);
        ctx.closePath();
        ctx.stroke();
      }
      if (!reduce) {
        t += 16;
        frame = requestAnimationFrame(draw);
      }
    };
    draw();

    return () => {
      disposed = true;
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", onResize);
      window.removeEventListener("mousemove", move);
      document.removeEventListener("mouseleave", leave);
    };
  }, [enabled, reduce]);

  if (!enabled) return null;
  return (
    <canvas
      ref={ref}
      aria-hidden="true"
      style={{ position: "fixed", inset: 0, width: "100%", height: "100%", zIndex: 0, pointerEvents: "none" }}
    />
  );
}
