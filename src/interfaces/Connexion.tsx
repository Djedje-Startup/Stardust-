import { useState, useEffect, useRef } from "react";
import type { FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FiMail, FiLock, FiEye, FiEyeOff, FiArrowRight, FiAlertCircle } from "react-icons/fi";

export interface AuthUser {
  id: number;
  name: string;
  email: string;
  role: "superadmin" | "admin" | "receptionniste";
  status: string;
  must_change_password: boolean;
  is_immutable: boolean;
}

interface LoginProps {
  onLogin?: (user: AuthUser, passwordUsed: string) => void;
}

const FONT =
  "'DM Sans', ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif";

/* ───────────── Ciel étoilé (canvas) ─────────────
   Étoiles qui scintillent, dérive lente, léger effet de profondeur
   avec la souris, et une étoile filante de temps en temps. */

interface Star {
  x: number; y: number; r: number; a: number; sp: number; ph: number; z: number; glow: boolean;
}

function rng(seed: number) {
  return () => {
    seed |= 0;
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function Starfield() {
  const hostRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const host = hostRef.current;
    const canvas = canvasRef.current;
    if (!host || !canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let w = 0, h = 0, raf = 0;
    let stars: Star[] = [];
    let mx = 0, my = 0, tx = 0, ty = 0;
    let shoot: { x: number; y: number; vx: number; vy: number; t: number; max: number } | null = null;
    let nextShoot = -1;

    const build = () => {
      const rand = rng(7);
      const n = Math.max(70, Math.min(280, Math.round((w * h) / 5000)));
      stars = Array.from({ length: n }, () => {
        const z = 0.25 + rand() * 0.75;
        const r = 0.35 + z * z * 1.1 + (rand() < 0.04 ? 0.6 : 0);
        return { x: rand(), y: rand(), r, a: 0.35 + rand() * 0.65, sp: 0.6 + rand() * 2.2, ph: rand() * 6.28, z, glow: r > 1.25 };
      });
    };

    const draw = (t: number) => {
      ctx.clearRect(0, 0, w, h);
      ctx.fillStyle = "#ffffff";
      for (const pass of [false, true]) {
        ctx.shadowBlur = pass ? 10 : 0;
        ctx.shadowColor = "rgba(255,255,255,0.9)";
        for (const s of stars) {
          if (s.glow !== pass) continue;
          const px = (((s.x * w + t * 0.006 * s.z + tx * 16 * s.z) % w) + w) % w;
          const py = s.y * h + ty * 12 * s.z;
          ctx.globalAlpha = reduce ? s.a : s.a * (0.5 + 0.5 * Math.sin(t * 0.001 * s.sp + s.ph));
          ctx.beginPath();
          ctx.arc(px, py, s.r, 0, 6.2832);
          ctx.fill();
        }
      }
      ctx.shadowBlur = 0;
      ctx.globalAlpha = 1;

      if (shoot) {
        const k = Math.sin(Math.PI * (shoot.t / shoot.max));
        const len = 150;
        const mag = Math.hypot(shoot.vx, shoot.vy);
        const tailX = shoot.x - (shoot.vx / mag) * len;
        const tailY = shoot.y - (shoot.vy / mag) * len;
        const g = ctx.createLinearGradient(tailX, tailY, shoot.x, shoot.y);
        g.addColorStop(0, "rgba(255,255,255,0)");
        g.addColorStop(1, `rgba(255,255,255,${0.85 * k})`);
        ctx.strokeStyle = g;
        ctx.lineWidth = 1.2;
        ctx.lineCap = "round";
        ctx.beginPath();
        ctx.moveTo(tailX, tailY);
        ctx.lineTo(shoot.x, shoot.y);
        ctx.stroke();
      }
    };

    const resize = () => {
      const rect = host.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      w = rect.width;
      h = rect.height;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      build();
      draw(0);
    };

    let last = 0;
    const tick = (now: number) => {
      const dt = Math.min(64, now - (last || now));
      last = now;
      tx += (mx - tx) * 0.05;
      ty += (my - ty) * 0.05;

      if (nextShoot < 0) nextShoot = now + 2500;
      if (!shoot && now > nextShoot) {
        const ang = (22 + Math.random() * 16) * (Math.PI / 180);
        shoot = {
          x: w * (0.15 + Math.random() * 0.5),
          y: h * (0.04 + Math.random() * 0.28),
          vx: Math.cos(ang) * 0.55,
          vy: Math.sin(ang) * 0.55,
          t: 0,
          max: 1000,
        };
      }
      if (shoot) {
        shoot.x += shoot.vx * dt;
        shoot.y += shoot.vy * dt;
        shoot.t += dt;
        if (shoot.t > shoot.max) {
          shoot = null;
          nextShoot = now + 7000 + Math.random() * 6000;
        }
      }
      draw(now);
      raf = requestAnimationFrame(tick);
    };

    const onMove = (e: MouseEvent) => {
      mx = (e.clientX / window.innerWidth - 0.5) * 2;
      my = (e.clientY / window.innerHeight - 0.5) * 2;
    };

    const ro = new ResizeObserver(resize);
    ro.observe(host);
    resize();
    if (!reduce) {
      window.addEventListener("mousemove", onMove);
      raf = requestAnimationFrame(tick);
    }
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("mousemove", onMove);
      ro.disconnect();
    };
  }, []);

  return (
    <div ref={hostRef} className="absolute inset-0" aria-hidden="true">
      <canvas ref={canvasRef} className="h-full w-full" />
    </div>
  );
}

// Étoiles du bouton (même ciel que l'onglet actif du menu)
const BTN_STARS: { x: number; y: number; s: number; d: number; t: number }[] = [
  { x: 6, y: 30, s: 1.5, d: 3.2, t: 0 },
  { x: 14, y: 72, s: 1, d: 2.6, t: 0.8 },
  { x: 24, y: 20, s: 1, d: 3.8, t: 1.5 },
  { x: 33, y: 64, s: 2, d: 4.2, t: 0.3 },
  { x: 46, y: 24, s: 1, d: 2.9, t: 2.1 },
  { x: 58, y: 78, s: 1.5, d: 3.5, t: 1.1 },
  { x: 68, y: 18, s: 1, d: 3.1, t: 0.5 },
  { x: 78, y: 58, s: 2, d: 3.6, t: 2.6 },
  { x: 88, y: 28, s: 1.5, d: 3.9, t: 1.3 },
  { x: 95, y: 70, s: 1, d: 2.8, t: 1.7 },
];

export default function Login({ onLogin }: LoginProps) {
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [showPass, setShowPass] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [mounted, setMounted] = useState(false);
  const emailRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const t = setTimeout(() => {
      setMounted(true);
      emailRef.current?.focus();
    }, 50);
    return () => clearTimeout(t);
  }, []);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError("");
    if (!email.trim() || !password.trim()) {
      setError("Veuillez remplir tous les champs.");
      return;
    }
    setLoading(true);
    try {
      const result = await invoke<{ success: boolean; error?: string; user?: AuthUser }>(
        "login",
        { request: { email: email.trim(), password } }
      );
      if (result.success && result.user) {
        onLogin?.(result.user, password);
      } else {
        setError(result.error || "Email ou mot de passe incorrect.");
      }
    } catch (err) {
      setError(`Erreur de connexion: ${err}`);
    } finally {
      setLoading(false);
    }
  }

  const field =
    "group relative rounded-[12px] border bg-white transition-all duration-200 focus-within:border-[#111] focus-within:shadow-[0_0_0_4px_rgba(17,17,17,0.06)]";
  const input =
    "h-[48px] w-full border-none bg-transparent pl-11 pr-11 text-[14px] text-[#111] outline-none placeholder:text-[#A1A1AA]";
  const icon =
    "pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-[#A1A1AA] transition-colors duration-200 group-focus-within:text-[#111]";

  return (
    <div
      className={`fixed inset-0 flex gap-3 bg-[#F4F4F1] p-3 text-[#111] antialiased transition-opacity duration-500 max-[900px]:flex-col ${
        mounted ? "opacity-100" : "opacity-0"
      }`}
      style={{ fontFamily: FONT }}
    >
      <style>{`
        @import url('https://fonts.googleapis.com/css2?family=DM+Sans:wght@300;400;500;600;700&display=swap');

        button, input { font-family: inherit; }
        @keyframes lnReveal { from { transform: translateY(108%); } to { transform: translateY(0); } }
        @keyframes lnRise { from { opacity: 0; transform: translateY(14px); } to { opacity: 1; transform: translateY(0); } }
        @keyframes lnFade { from { opacity: 0; } to { opacity: 1; } }
        @keyframes lnTwinkle {
          0%, 100% { opacity: 0.12; transform: scale(0.7); }
          50%      { opacity: 1;    transform: scale(1.3); }
        }
        @keyframes lnShake {
          10%, 90% { transform: translateX(-2px); }
          20%, 80% { transform: translateX(3px); }
          30%, 50%, 70% { transform: translateX(-3px); }
          40%, 60% { transform: translateX(3px); }
        }
        @keyframes lnSpin { to { transform: rotate(360deg); } }
        .ln-line  { display: block; animation: lnReveal 1s cubic-bezier(0.22, 1, 0.36, 1) both; }
        .ln-rise  { animation: lnRise 0.8s cubic-bezier(0.22, 1, 0.36, 1) both; }
        .ln-fade  { animation: lnFade 1.4s ease both; }
        input:-webkit-autofill { -webkit-box-shadow: 0 0 0 40px #fff inset; -webkit-text-fill-color: #111; }
        @media (prefers-reduced-motion: reduce) {
          .ln-line, .ln-rise, .ln-fade, .ln-star { animation: none !important; }
        }
      `}</style>

      {/* ── Ciel étoilé ── */}
      <section
        className="relative flex-[1.2] overflow-hidden rounded-[22px] max-[900px]:h-[168px] max-[900px]:flex-none"
        style={{ background: "radial-gradient(120% 90% at 18% 0%, #171717 0%, #080808 55%, #030303 100%)" }}
      >
        {/* Voie lactée très discrète */}
        <div
          className="pointer-events-none absolute -left-1/4 top-[28%] h-[40%] w-[150%] -rotate-[24deg] blur-2xl"
          style={{ background: "radial-gradient(ellipse at center, rgba(255,255,255,0.085), transparent 65%)" }}
          aria-hidden="true"
        />
        <div className="ln-fade absolute inset-0" style={{ animationDelay: "0.2s" }}>
          <Starfield />
        </div>
        <div className="pointer-events-none absolute inset-x-0 bottom-0 h-[55%] bg-gradient-to-t from-black/70 to-transparent max-[900px]:hidden" />

        <div className="absolute left-9 top-8 flex items-center gap-3 max-[900px]:left-6 max-[900px]:top-6">
          <img
            src="/stardustlogo.png"
            alt=""
            className="h-8 w-8 object-contain"
            style={{ filter: "brightness(0) invert(1)" }}
          />
          <span className="text-[18px] font-semibold tracking-[-0.02em] text-white">Stardust</span>
        </div>

        <div className="absolute bottom-11 left-10 right-10 max-[900px]:hidden">
          <h2 className="text-[clamp(30px,3.6vw,52px)] font-medium leading-[1.06] tracking-[-0.035em] text-white">
            <span className="block overflow-hidden pb-[0.08em]">
              <span className="ln-line" style={{ animationDelay: "0.35s" }}>Tout votre parc scolaire,</span>
            </span>
            <span className="block overflow-hidden pb-[0.08em]">
              <span className="ln-line" style={{ animationDelay: "0.5s" }}>sous un seul ciel.</span>
            </span>
          </h2>
          <p className="ln-rise mt-5 max-w-[380px] text-[14px] leading-relaxed text-white/55" style={{ animationDelay: "0.9s" }}>
            Licences, abonnements et accès, réunis dans un seul tableau de bord.
          </p>
        </div>
      </section>

      {/* ── Formulaire ── */}
      <section className="relative flex flex-1 items-center justify-center overflow-y-auto px-6 py-10">
        <div className="ln-rise w-full max-w-[380px]" style={{ animationDelay: "0.45s" }}>
          <h1 className="text-[32px] font-semibold leading-none tracking-[-0.035em]">Connexion</h1>
          <p className="mt-3 text-[14px] text-[#71717A]">Accès réservé aux comptes autorisés.</p>

          <form onSubmit={handleSubmit} className="mt-9 flex flex-col gap-5" noValidate>
            <div>
              <label htmlFor="ln-email" className="mb-2 block text-[13px] font-medium text-[#111]">
                Email
              </label>
              <div className={`${field} ${error ? "border-[#111]" : "border-[#E7E7E4]"}`}>
                <FiMail size={16} className={icon} />
                <input
                  ref={emailRef}
                  id="ln-email"
                  type="email"
                  autoComplete="username"
                  placeholder="vous@stardust.com"
                  value={email}
                  onChange={(e) => { setEmail(e.target.value); setError(""); }}
                  className={input}
                />
              </div>
            </div>

            <div>
              <label htmlFor="ln-pass" className="mb-2 block text-[13px] font-medium text-[#111]">
                Mot de passe
              </label>
              <div className={`${field} ${error ? "border-[#111]" : "border-[#E7E7E4]"}`}>
                <FiLock size={16} className={icon} />
                <input
                  id="ln-pass"
                  type={showPass ? "text" : "password"}
                  autoComplete="current-password"
                  placeholder="••••••••••"
                  value={password}
                  onChange={(e) => { setPassword(e.target.value); setError(""); }}
                  className={input}
                />
                <button
                  type="button"
                  className="absolute bottom-0 right-0 top-0 flex w-12 cursor-pointer items-center justify-center rounded-r-[12px] border-none bg-transparent text-[#A1A1AA] transition-colors duration-150 hover:text-[#111]"
                  onClick={() => setShowPass((v) => !v)}
                  tabIndex={-1}
                  aria-label={showPass ? "Masquer le mot de passe" : "Afficher le mot de passe"}
                >
                  {showPass ? <FiEyeOff size={16} /> : <FiEye size={16} />}
                </button>
              </div>
            </div>

            {error && (
              <div
                role="alert"
                className="flex items-start gap-2.5 rounded-[12px] border border-[#111] bg-white px-3.5 py-3 text-[13px] leading-snug text-[#111] animate-[lnShake_0.4s_cubic-bezier(0.36,0.07,0.19,0.97)]"
              >
                <FiAlertCircle size={15} className="mt-px shrink-0" />
                <span>{error}</span>
              </div>
            )}

            <button
              type="submit"
              disabled={loading}
              className="group relative mt-1 flex h-[50px] w-full cursor-pointer items-center justify-center overflow-hidden rounded-[12px] border-none text-[14px] font-semibold text-white transition-all duration-200 hover:shadow-[0_10px_28px_-10px_rgba(0,0,0,0.55)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#111] focus-visible:ring-offset-2 focus-visible:ring-offset-[#F4F4F1] active:scale-[0.99] disabled:cursor-not-allowed disabled:opacity-80"
              style={{ background: "linear-gradient(180deg, #1B1B1B 0%, #0A0A0A 100%)" }}
            >
              <span className="pointer-events-none absolute inset-0" aria-hidden="true">
                {BTN_STARS.map((st, i) => (
                  <span
                    key={i}
                    className="ln-star absolute rounded-full bg-white"
                    style={{
                      left: `${st.x}%`,
                      top: `${st.y}%`,
                      width: st.s,
                      height: st.s,
                      boxShadow: st.s >= 2 ? "0 0 4px 1px rgba(255,255,255,0.7)" : undefined,
                      animation: `lnTwinkle ${st.d}s ease-in-out ${st.t}s infinite`,
                    }}
                  />
                ))}
              </span>
              <span className="relative z-[1] flex items-center gap-2">
                {loading ? (
                  <>
                    <span className="h-[16px] w-[16px] animate-[lnSpin_0.7s_linear_infinite] rounded-full border-2 border-white/30 border-t-white" />
                    Connexion…
                  </>
                ) : (
                  <>
                    Se connecter
                    <FiArrowRight size={16} className="transition-transform duration-200 group-hover:translate-x-0.5" />
                  </>
                )}
              </span>
            </button>
          </form>
        </div>
      </section>
    </div>
  );
}