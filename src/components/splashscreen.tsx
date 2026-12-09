// SplashScreen.tsx
import { useEffect, useRef, useState } from 'react';
import type { MutableRefObject } from 'react';

interface SplashScreenProps {
  onFinish?: () => void;
  duration?: number;
}

type Phase = 'load' | 'warp' | 'out';

interface Star {
  x: number;
  y: number;
  z: number;
}

const FONT =
  "'DM Sans', ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif";
const WORD = 'Stardust'.split('');

/* ───────────── Voyage dans les étoiles ─────────────
   Les étoiles viennent vers nous, de plus en plus vite pendant le
   chargement, puis filent en traînées lumineuses quand tout est prêt. */

function Starfield({ progress, phase }: { progress: MutableRefObject<number>; phase: MutableRefObject<Phase> }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    let w = 0, h = 0, f = 0, raf = 0, last = 0, warp = 0;
    const stars: Star[] = [];

    const spawn = (s: Star, initial: boolean) => {
      s.x = Math.random() * 2 - 1;
      s.y = Math.random() * 2 - 1;
      s.z = initial ? 0.04 + Math.random() * 0.96 : 1;
    };

    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      w = window.innerWidth;
      h = window.innerHeight;
      f = Math.max(w, h) * 0.5;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = '#030303';
      ctx.fillRect(0, 0, w, h);
      const n = Math.max(160, Math.min(380, Math.round((w * h) / 4500)));
      stars.length = 0;
      for (let i = 0; i < n; i++) {
        const s = { x: 0, y: 0, z: 1 };
        spawn(s, true);
        stars.push(s);
      }
    };

    const tick = (now: number) => {
      const dt = Math.min(48, now - (last || now));
      last = now;

      if (phase.current !== 'load') warp = Math.min(1, warp + dt / 800);
      const speed = 0.00007 * (1 + progress.current * 1.6) * (1 + warp * warp * 26);
      const cx = w / 2, cy = h / 2;

      // léger voile : laisse une traînée derrière chaque étoile
      ctx.globalAlpha = 1;
      ctx.fillStyle = `rgba(3,3,3,${0.32 - warp * 0.12})`;
      ctx.fillRect(0, 0, w, h);
      ctx.strokeStyle = '#fff';
      ctx.fillStyle = '#fff';
      ctx.lineCap = 'round';

      for (const s of stars) {
        const pz = s.z;
        s.z -= speed * dt;
        const ax = cx + (s.x / pz) * f, ay = cy + (s.y / pz) * f;
        const bx = cx + (s.x / s.z) * f, by = cy + (s.y / s.z) * f;
        if (s.z <= 0.01 || Math.abs(bx - cx) > w / 2 + 60 || Math.abs(by - cy) > h / 2 + 60) {
          spawn(s, false);
          continue;
        }
        const depth = 1 - s.z;
        const lw = 0.4 + depth * 1.5;
        ctx.globalAlpha = Math.min(1, depth * 1.5) * 0.95;
        ctx.lineWidth = lw;
        ctx.beginPath();
        ctx.moveTo(ax, ay);
        ctx.lineTo(bx, by);
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(bx, by, lw / 2, 0, 6.2832);
        ctx.fill();
      }
      raf = requestAnimationFrame(tick);
    };

    resize();
    window.addEventListener('resize', resize);
    if (reduce) {
      // image fixe : quelques étoiles immobiles
      ctx.fillStyle = '#fff';
      for (const s of stars) {
        ctx.globalAlpha = 0.2 + (1 - s.z) * 0.7;
        ctx.beginPath();
        ctx.arc(w / 2 + (s.x / s.z) * f, h / 2 + (s.y / s.z) * f, 0.4 + (1 - s.z) * 0.9, 0, 6.2832);
        ctx.fill();
      }
    } else {
      raf = requestAnimationFrame(tick);
    }
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('resize', resize);
    };
  }, [progress, phase]);

  return <canvas ref={canvasRef} className="sp-canvas" aria-hidden="true" />;
}

export default function SplashScreen({ onFinish, duration = 6000 }: SplashScreenProps) {
  const [phase, setPhaseState] = useState<Phase>('load');
  const phaseRef = useRef<Phase>('load');
  const progressRef = useRef(0);
  const barRef = useRef<HTMLDivElement>(null);
  const pctRef = useRef<HTMLSpanElement>(null);
  const finishRef = useRef(onFinish);
  finishRef.current = onFinish;

  const setPhase = (p: Phase) => {
    phaseRef.current = p;
    setPhaseState(p);
  };

  useEffect(() => {
    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const start = performance.now();
    const timers: number[] = [];
    let raf = 0;

    const step = (now: number) => {
      const p = Math.min(1, (now - start) / duration);
      progressRef.current = p;
      if (barRef.current) barRef.current.style.transform = `scaleX(${p})`;
      if (pctRef.current) pctRef.current.textContent = String(Math.round(p * 100));

      if (p < 1) {
        raf = requestAnimationFrame(step);
      } else {
        setPhase('warp');
        timers.push(
          window.setTimeout(() => {
            setPhase('out');
            timers.push(window.setTimeout(() => finishRef.current?.(), 500));
          }, reduce ? 150 : 1000),
        );
      }
    };
    raf = requestAnimationFrame(step);

    return () => {
      cancelAnimationFrame(raf);
      timers.forEach(clearTimeout);
    };
  }, [duration]);

  return (
    <div className={`sp-root ${phase === 'out' ? 'sp-out' : ''} ${phase !== 'load' ? 'sp-warp' : ''}`} style={{ fontFamily: FONT }}>
      <Starfield progress={progressRef} phase={phaseRef} />
      <div className="sp-vignette" aria-hidden="true" />

      <main className="sp-center">
        <div className="sp-logo-wrap">
          <span className="sp-halo" aria-hidden="true" />
          <img src="/stardustlogo.png" alt="" className="sp-logo" />
        </div>

        <h1 className="sp-word" aria-label="Stardust">
          {WORD.map((c, i) => (
            <span key={i} className="sp-letter" style={{ animationDelay: `${0.55 + i * 0.05}s` }} aria-hidden="true">
              {c}
            </span>
          ))}
        </h1>
        <p className="sp-sub">Administration</p>
      </main>

      <div className="sp-progress" role="progressbar" aria-label="Chargement" aria-valuemin={0} aria-valuemax={100}>
        <div className="sp-track">
          <div ref={barRef} className="sp-fill" />
        </div>
        <span className="sp-pct">
          <span ref={pctRef}>0</span> %
        </span>
      </div>

      <style>{`
        @import url('https://fonts.googleapis.com/css2?family=DM+Sans:wght@300;400;500;600;700&display=swap');

        .sp-root {
          position: fixed;
          inset: 0;
          z-index: 9999;
          background: #030303;
          color: #fff;
          overflow: hidden;
          -webkit-font-smoothing: antialiased;
          transition: opacity 0.5s ease;
          animation: spFade 0.8s ease both;
        }
        .sp-root.sp-out { opacity: 0; }

        .sp-canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }

        /* assombrit légèrement le centre pour garder le logo lisible */
        .sp-vignette {
          position: absolute;
          inset: 0;
          pointer-events: none;
          background:
            radial-gradient(circle at 50% 46%, rgba(3,3,3,0.78) 0%, rgba(3,3,3,0.35) 24%, transparent 46%),
            radial-gradient(circle at 50% 50%, transparent 55%, rgba(0,0,0,0.55) 100%);
        }

        .sp-center {
          position: absolute;
          inset: 0;
          display: flex;
          flex-direction: column;
          align-items: center;
          justify-content: center;
          text-align: center;
          padding: 0 24px 6vh;
        }

        /* Logo */
        .sp-logo-wrap {
          position: relative;
          width: 92px;
          height: 92px;
          margin-bottom: 30px;
          animation: spLogo 1.2s cubic-bezier(0.22, 1, 0.36, 1) 0.15s both;
          transition: transform 1s cubic-bezier(0.22, 1, 0.36, 1);
        }
        .sp-warp .sp-logo-wrap { transform: scale(1.08); }
        .sp-logo {
          position: relative;
          z-index: 1;
          width: 100%;
          height: 100%;
          object-fit: contain;
          filter: brightness(0) invert(1) drop-shadow(0 0 18px rgba(255,255,255,0.28));
        }
        .sp-halo {
          position: absolute;
          left: 50%;
          top: 50%;
          width: 260px;
          height: 260px;
          transform: translate(-50%, -50%);
          border-radius: 50%;
          background: radial-gradient(circle, rgba(255,255,255,0.11) 0%, transparent 68%);
          animation: spBreath 4.5s ease-in-out infinite;
        }

        /* Nom */
        .sp-word {
          margin: 0;
          font-size: 46px;
          font-weight: 500;
          line-height: 1;
          letter-spacing: -0.035em;
          color: #fff;
          transition: opacity 0.6s ease;
        }
        .sp-letter {
          display: inline-block;
          animation: spLetter 0.9s cubic-bezier(0.22, 1, 0.36, 1) both;
        }
        .sp-sub {
          margin: 14px 0 0;
          font-size: 14px;
          font-weight: 400;
          color: rgba(255,255,255,0.5);
          animation: spRise 0.9s cubic-bezier(0.22, 1, 0.36, 1) 1.1s both;
          transition: opacity 0.6s ease;
        }
        .sp-warp .sp-word, .sp-warp .sp-sub { opacity: 0; }

        /* Progression */
        .sp-progress {
          position: absolute;
          left: 50%;
          bottom: 48px;
          transform: translateX(-50%);
          width: 220px;
          display: flex;
          flex-direction: column;
          align-items: center;
          gap: 12px;
          animation: spRise 0.9s ease 1.3s both;
          transition: opacity 0.5s ease;
        }
        .sp-warp .sp-progress { opacity: 0; }
        .sp-track { width: 100%; height: 1.5px; background: rgba(255,255,255,0.14); overflow: hidden; border-radius: 2px; }
        .sp-fill {
          width: 100%;
          height: 100%;
          background: #fff;
          transform: scaleX(0);
          transform-origin: left;
          box-shadow: 0 0 8px rgba(255,255,255,0.7);
        }
        .sp-pct { font-size: 12px; color: rgba(255,255,255,0.45); font-variant-numeric: tabular-nums; }

        @keyframes spFade { from { opacity: 0; } to { opacity: 1; } }
        @keyframes spLogo {
          from { opacity: 0; transform: scale(0.88); filter: blur(8px); }
          to   { opacity: 1; transform: scale(1);    filter: blur(0); }
        }
        @keyframes spLetter {
          from { opacity: 0; transform: translateY(0.35em); filter: blur(6px); }
          to   { opacity: 1; transform: translateY(0);      filter: blur(0); }
        }
        @keyframes spRise {
          from { opacity: 0; transform: translateY(8px); }
          to   { opacity: 1; transform: translateY(0); }
        }
        .sp-progress { animation-name: spRiseC; }
        @keyframes spRiseC {
          from { opacity: 0; transform: translate(-50%, 8px); }
          to   { opacity: 1; transform: translate(-50%, 0); }
        }
        @keyframes spBreath {
          0%, 100% { opacity: 0.6; transform: translate(-50%, -50%) scale(1); }
          50%      { opacity: 1;   transform: translate(-50%, -50%) scale(1.08); }
        }

        @media (max-width: 480px) {
          .sp-logo-wrap { width: 72px; height: 72px; margin-bottom: 24px; }
          .sp-word { font-size: 36px; }
        }
        @media (prefers-reduced-motion: reduce) {
          .sp-root, .sp-logo-wrap, .sp-letter, .sp-sub, .sp-progress, .sp-halo { animation: none !important; }
        }
      `}</style>
    </div>
  );
}