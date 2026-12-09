// frontend/src/components/CleActivation.tsx - CLÉS 3D + PANNEAU DE DÉTAILS (noir & blanc)

import { useState, useEffect, useMemo, useRef } from "react";
import type { MouseEvent } from "react";
import { invoke } from '@tauri-apps/api/core';
import EtablissementForm, { EtablissementInfo } from './EtablissementForm';
import { FiAlertCircle } from 'react-icons/fi';

// ================================================================
// TYPES (inchangés : ils reflètent le backend)
// ================================================================

interface ActivationKey {
  id: number;
  key: string;
  school: string;
  plan: string;
  status: "active" | "expired" | "suspended" | "revoked";
  created: string;
  expires: string;
  uses: number;
  maxUses: number;
  hwLock: boolean;
  twoFa: boolean;
  ipRestrict: boolean;
  fingerprint: string;
  lastUsed: string;
  city: string;
  secScore: number;
  revocations: number;
  hash: string;
  activationMethod: "online" | "usb" | "file";
  events: Array<{
    dot: string;
    event: string;
    time: string;
  }>;
}

// ✅ Forme brute renvoyée par la commande Tauri `get_all_licences` (snake_case).
// Ne PAS utiliser directement dans l'UI — passer par mapActivationKey.
interface RawActivationKey {
  id: number;
  key_text: string;
  school_name: string;
  nom_etablissement?: string | null;
  plan: string;
  status: ActivationKey["status"];
  created_at: string;
  expires_at: string;
  uses: number;
  hw_lock: number;
  two_fa: number;
  ip_restrict: number;
  fingerprint: string | null;
  sec_score: number;
  revocations: number;
  key_hash: string;
  activation_method: ActivationKey["activationMethod"];
}

function mapActivationKey(raw: RawActivationKey): ActivationKey {
  return {
    id: raw.id,
    key: raw.key_text,
    school: raw.nom_etablissement || raw.school_name || "Établissement inconnu",
    plan: raw.plan,
    status: raw.status,
    created: raw.created_at,
    expires: raw.expires_at,
    uses: raw.uses,
    // ⚠️ Pas encore suivi par clé côté backend — valeur par défaut
    maxUses: 5,
    hwLock: raw.hw_lock === 1,
    twoFa: raw.two_fa === 1,
    ipRestrict: raw.ip_restrict === 1,
    fingerprint: raw.fingerprint || "",
    // ⚠️ Colonnes DB existantes mais pas encore exposées par get_all_licences
    lastUsed: "",
    city: "",
    secScore: raw.sec_score,
    revocations: raw.revocations,
    hash: raw.key_hash,
    activationMethod: raw.activation_method,
    events: [],
  };
}

interface Offre {
  offre_id: string;
  code: string;
  nom: string;
  description?: string;
  duree: string;
  prix: number;
  devise: string;
  prix_original?: number;
  reduction_pourcentage?: number;
  fonctionnalites?: any;
  est_populaire: boolean;
  est_meilleur_rapport: boolean;
  icon?: string;
  couleur?: string;
  ordre_affichage: number;
}

interface LicenceFile {
  licence_id: string;
  licence_key: string;
  school_id: string;
  plan: string;
  issued_at: string;
  expires_at: string;
  max_version: string;
  install_limit: number;
  signature: string;
  public_key: string;
}

interface Toast {
  msg: string;
  type: "green" | "red" | "amber" | "blue";
}

// Formulaire de génération (ne pas l'appeler FormData : ça masquerait le type global du navigateur)
interface KeyForm {
  school: string;
  offre_id: string;
  plan: string;
  hwLock: boolean;
  twoFa: boolean;
  ipRestrict: boolean;
  ipRange: string;
  autoRevoke: boolean;
  activationMethod: "online" | "usb" | "file";
  note: string;
}

interface SecurityOption {
  key: keyof Pick<KeyForm, "hwLock" | "twoFa" | "ipRestrict" | "autoRevoke">;
  icon: string;
  name: string;
  desc: string;
}

interface CleActivationProps {
  onNotify?: (message: string, type: string) => void;
}

// ================================================================
// ICONS
// ================================================================

const Ico = ({ d, s = 14, sw = 1.5 }: { d: string; s?: number; sw?: number }) => (
  <svg width={s} height={s} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={sw} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d={d} />
  </svg>
);

const I = {
  key:     "M21 2l-2 2m-7.61 7.61a5.5 5.5 0 1 1-7.778 7.778 5.5 5.5 0 0 1 7.777-7.777zm0 0L15.5 7.5m0 0l3 3L22 7l-3-3m-3.5 3.5L19 4",
  plus:    "M12 5v14M5 12h14",
  copy:    "M8 4H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8l-4-4H8zM14 4v4h4",
  search:  "M21 21l-6-6m2-5a7 7 0 1 1-14 0 7 7 0 0 1 14 0z",
  close:   "M18 6L6 18M6 6l12 12",
  check:   "M20 6L9 17l-5-5",
  refresh: "M23 4v6h-6M1 20v-6h6M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15",
  shield:  "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z",
  ban:     "M18.364 18.364A9 9 0 0 0 5.636 5.636m12.728 12.728A9 9 0 0 1 5.636 5.636m12.728 12.728L5.636 5.636",
  lock:    "M19 11H5a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7a2 2 0 0 0-2-2zM7 11V7a5 5 0 0 1 10 0v4",
  warn:    "M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0zM12 9v4M12 17h.01",
  clock:   "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM12 6v6l4 2",
  download:"M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 0-2-2v-4M7 10l5 5 5-5M12 15V3",
  trash:   "M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2",
  export:  "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12",
  chip:    "M9 3H5a2 2 0 0 0-2 2v4m6-6h6m-6 0v18m6-18h4a2 2 0 0 1 2 2v4m-6-6v18m0 0H9m6 0h4a2 2 0 0 0 2-2v-4M3 9v6m18-6v6M3 15h2m14 0h2M3 9h2m14 0h2",
  fingerp: "M12 10c-1.1 0-2 .9-2 2M18 10c0 4.4-1.8 8-6 8s-6-3.6-6-8a6 6 0 0 1 12 0zM12 2a8 8 0 0 0-8 8",
  globe:   "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z",
  network: "M9 3H5a2 2 0 0 0-2 2v4m6-6h10a2 2 0 0 1 2 2v4M9 3v18m0 0h10a2 2 0 0 0 2-2V9M9 21H5a2 2 0 0 1-2-2V9m0 0h18",
  hash:    "M4 9h16M4 15h16M10 3L8 21M16 3l-2 18",
  chevron: "M6 9l6 6 6-6",
};

// ================================================================
// CONSTANTES & HELPERS
// ================================================================

const METHOD_LABELS: Record<ActivationKey["activationMethod"], string> = {
  online: "En ligne",
  usb: "Clé USB",
  file: "Fichier .licpkg",
};

const STATUS_LABELS: Record<ActivationKey["status"], string> = {
  active: "Actif",
  expired: "Expiré",
  suspended: "Suspendu",
  revoked: "Révoqué",
};

function seg(): string { return Math.random().toString(36).substring(2,6).toUpperCase(); }
function genKey(): string { return `SCO-2025-${seg()}-${seg()}`; }

const hash = (s: string) => {
  let x = 0;
  for (const ch of s) x = (x * 31 + ch.charCodeAt(0)) >>> 0;
  return x;
};

const fmtDate = (d?: string) => {
  if (!d) return "—";
  const t = new Date(d);
  return isNaN(t.getTime()) ? d : t.toLocaleDateString("fr-FR");
};

/**
 * ✅ Normalise les valeurs de l'établissement pour correspondre aux CHECK constraints de la base de données
 */
function normalizeEtablissementInfo(etablissement: EtablissementInfo): EtablissementInfo {
  const type_etablissement = (etablissement.type_etablissement || 'PRIVE').toUpperCase();
  const statut_juridique = (etablissement.statut_juridique || 'AUTRE').toUpperCase();
  const statut = (etablissement.statut || 'ACTIF').toUpperCase();

  const validTypes = ['PUBLIC', 'PRIVE', 'MIXTE'];
  const validJuridique = ['SARL', 'SA', 'ASSOCIATION', 'GIE', 'AUTRE'];
  const validStatut = ['ACTIF', 'INACTIF', 'EN_ATTENTE'];

  return {
    id_etablissement: etablissement.id_etablissement || '',
    nom: etablissement.nom || '',
    sigle: etablissement.sigle || null,
    numero_agrement: etablissement.numero_agrement || '',
    numero_fiscal: etablissement.numero_fiscal || '',
    registre_commerciale: etablissement.registre_commerciale || null,
    type_etablissement: validTypes.includes(type_etablissement) ? type_etablissement : 'PRIVE',
    statut_juridique: validJuridique.includes(statut_juridique) ? statut_juridique : 'AUTRE',
    pays: etablissement.pays || "Côte d'Ivoire",
    region: etablissement.region || 'Abidjan',
    ville: etablissement.ville || 'Abidjan',
    commune: etablissement.commune || null,
    quartier: etablissement.quartier || null,
    adresse: etablissement.adresse || 'N/A',
    code_postal: etablissement.code_postal || null,
    telephone_principal: etablissement.telephone_principal || '00000000',
    telephone_secondaire: etablissement.telephone_secondaire || null,
    email: etablissement.email || null,
    site_web: etablissement.site_web || null,
    annee_scolaire_debut: etablissement.annee_scolaire_debut || '2025',
    annee_scolaire_fin: etablissement.annee_scolaire_fin || '2026',
    statut: validStatut.includes(statut) ? statut : 'ACTIF',
  };
}

// Styles partagés (noir & blanc)
const btn = "inline-flex h-9 cursor-pointer items-center justify-center gap-2 rounded-[10px] border px-3.5 text-[13px] font-medium transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-40";
const btnLight = `${btn} border-[#E7E7E4] bg-white text-[#111] hover:border-[#CFCFCA]`;
const btnDark = `${btn} border-[#111] bg-[#111] text-white hover:bg-[#2A2A2A]`;
const field = "w-full rounded-[10px] border border-[#E7E7E4] bg-white px-3 py-2 text-[13px] text-[#111] outline-none transition-colors focus:border-[#111]";
const label = "mb-1.5 flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.14em] text-[#71717A]";
const iconBtn = "flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg border border-[#E7E7E4] bg-white text-[#52525B] transition-colors hover:border-[#111] hover:text-[#111]";

// ================================================================
// PETITS COMPOSANTS
// ================================================================

function StatusPill({ status }: { status: ActivationKey["status"] }) {
  const cls: Record<ActivationKey["status"], string> = {
    active: "border-[#D4D4D8] bg-white text-[#111]",
    expired: "border-[#E7E7E4] bg-[#F4F4F5] text-[#71717A]",
    suspended: "border-[#111] bg-[#111] text-white",
    revoked: "border-[#111] bg-white text-[#111]",
  };
  return (
    <span className={`inline-flex shrink-0 items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium ${cls[status] || cls.expired}`}>
      <span className="h-1.5 w-1.5 rounded-full bg-current" />
      {STATUS_LABELS[status] || status}
    </span>
  );
}

function PlanPill({ plan }: { plan: string }) {
  return <span className="inline-flex shrink-0 items-center rounded-md border border-[#E7E7E4] bg-[#F4F4F5] px-2 py-0.5 text-[11px] font-medium text-[#52525B]">{plan}</span>;
}

function SecurityScore({ score }: { score: number }) {
  return (
    <div className="flex items-center gap-2">
      <div className="h-1 w-24 overflow-hidden rounded-full bg-[#E7E7E4]"><div className="h-full rounded-full bg-[#111]" style={{ width: `${Math.min(score, 100)}%` }} /></div>
      <span className="min-w-[24px] text-[12px] font-semibold tabular-nums text-[#111]">{score}</span>
    </div>
  );
}

function Toggle({ on }: { on: boolean }) {
  return (
    <div className={`relative h-5 w-9 shrink-0 rounded-full border transition-colors duration-200 ${on ? "border-[#111] bg-[#111]" : "border-[#D4D4D8] bg-[#E7E7E4]"}`}>
      <div className={`absolute left-0.5 top-0.5 h-3.5 w-3.5 rounded-full bg-white transition-transform duration-200 ${on ? "translate-x-4" : ""}`} />
    </div>
  );
}

function Checkbox({ checked, onChange }: { checked: boolean; onChange: () => void }) {
  return (
    <div
      className={`flex h-[18px] w-[18px] cursor-pointer items-center justify-center rounded-md border transition-colors ${checked ? "border-[#111] bg-[#111] text-white" : "border-[#D4D4D8] bg-white"}`}
      onClick={(e) => { e.stopPropagation(); onChange(); }}
    >
      {checked && <Ico d={I.check} s={11} sw={3} />}
    </div>
  );
}

// ✅ Menu déroulant personnalisé (remplace le <select> natif pour les filtres)
function SelectBox({ value, onChange, options }: { value: string; onChange: (v: string) => void; options: { value: string; label: string }[] }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: globalThis.MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const current = options.find(o => o.value === value) || options[0];

  return (
    <div className="relative" ref={ref}>
      <button
        type="button"
        onClick={() => setOpen(o => !o)}
        aria-haspopup="listbox"
        aria-expanded={open}
        className={`inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border bg-white px-3.5 text-[13px] font-medium text-[#111] transition-colors ${open ? "border-[#111]" : "border-[#E7E7E4] hover:border-[#CFCFCA]"}`}
      >
        {current?.label}
        <span className={`text-[#A1A1AA] transition-transform duration-200 ${open ? "rotate-180" : ""}`}><Ico d={I.chevron} s={14} /></span>
      </button>
      {open && (
        <div
          role="listbox"
          className="absolute left-0 top-[calc(100%+6px)] z-50 w-max min-w-full rounded-xl border border-[#E7E7E4] bg-white p-1 shadow-[0_12px_28px_rgba(0,0,0,0.08)] animate-[kaFadeIn_0.15s]"
        >
          {options.map(o => (
            <button
              key={o.value}
              type="button"
              role="option"
              aria-selected={o.value === value}
              onClick={() => { onChange(o.value); setOpen(false); }}
              className={`flex w-full cursor-pointer items-center justify-between gap-6 rounded-lg px-3 py-2 text-left text-[13px] transition-colors hover:bg-[#F4F4F5] ${o.value === value ? "font-semibold text-[#111]" : "text-[#52525B]"}`}
            >
              {o.label}
              {o.value === value && <Ico d={I.check} s={13} sw={2.5} />}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

// ================================================================
// CLÉ 3D (CSS 3D : la clé est une extrusion de couches empilées en profondeur)
// ================================================================

const PALETTE: Record<ActivationKey["status"], { face: string; side: string; line: string; stroke: string }> = {
  active:    { face: "#111111", side: "#2B2B2B", line: "#FFFFFF", stroke: "none" },
  expired:   { face: "#D4D4D8", side: "#B4B4BA", line: "#111111", stroke: "none" },
  suspended: { face: "#71717A", side: "#585860", line: "#FFFFFF", stroke: "none" },
  revoked:   { face: "#FFFFFF", side: "#D6D6D1", line: "#111111", stroke: "#111111" },
};

// Silhouette de la clé : anneau, collerette, tige, et une « taille » (dents) unique par clé
function keyShape(seed: string): string {
  const h = hash(seed);
  let teeth = "";
  for (let i = 0; i < 6; i++) teeth += `M${128 + i * 12} 46h9v${6 + ((h >> (i * 3)) % 7) * 2}h-9z`;
  return (
    "M10 40a30 30 0 1 1 60 0a30 30 0 1 1 -60 0z" + // anneau (sens horaire)
    "M29 40a11 11 0 1 0 22 0a11 11 0 1 0 -22 0z" + // trou (sens inverse : percé)
    "M66 31h26v18h-26z" +
    "M92 27h7v26h-7z" +
    "M99 34H202a6 6 0 0 1 0 12H99z" +
    teeth
  );
}

function Key3D({ k, scale = 1, depth = 10, sway = false, className = "" }: { k: ActivationKey; scale?: number; depth?: number; sway?: boolean; className?: string }) {
  const [rot, setRot] = useState<{ x: number; y: number } | null>(null);
  const p = PALETTE[k.status] || PALETTE.expired;
  const d = useMemo(() => keyShape(`${k.key}${k.id}`), [k.key, k.id]);
  const step = 1.7;
  const half = (depth - 1) / 2;

  const onMove = (e: MouseEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    setRot({ x: (e.clientX - r.left) / r.width - 0.5, y: (e.clientY - r.top) / r.height - 0.5 });
  };
  const rest = `scale(${scale}) rotateX(-12deg) rotateY(-28deg) rotateZ(-8deg)`;
  const follow = rot ? `scale(${scale}) rotateX(${-12 - rot.y * 36}deg) rotateY(${-28 + rot.x * 80}deg) rotateZ(-8deg)` : rest;

  return (
    <div
      className={`relative flex items-center justify-center ${className}`}
      style={{ perspective: 900 }}
      onMouseMove={onMove}
      onMouseLeave={() => setRot(null)}
    >
      <div
        className={sway && !rot ? "ka-sway" : ""}
        style={{
          position: "relative", width: 220, height: 80, transformStyle: "preserve-3d",
          transform: follow, transition: rot ? "transform .12s ease-out" : "transform .6s ease",
          ["--s" as string]: scale,
        }}
      >
        {Array.from({ length: depth }, (_, i) => {
          const front = i === depth - 1;
          const edge = front || i === 0;
          return (
            <svg
              key={i}
              viewBox="0 0 220 80"
              width={220}
              height={80}
              aria-hidden
              style={{ position: "absolute", left: 0, top: 0, transform: `translateZ(${(i - half) * step}px)` }}
            >
              <path d={d} fill={edge ? p.face : p.side} stroke={p.stroke} strokeWidth={p.stroke === "none" ? 0 : 1.4} strokeLinejoin="round" />
              {front && (
                <g stroke={p.line} strokeWidth="1.2" strokeLinecap="round" fill="none" opacity="0.55">
                  <path d="M104 40H190" />
                  <circle cx="40" cy="15" r="2.2" fill={p.line} stroke="none" />
                  <path d="M40 40m-21 0a21 21 0 1 1 42 0" opacity="0.5" />
                </g>
              )}
            </svg>
          );
        })}
      </div>
    </div>
  );
}

// ================================================================
// TUILE CLÉ (liste)
// ================================================================

function KeyTile({ k, active, checked, onOpen, onCheck }: { k: ActivationKey; active: boolean; checked: boolean; onOpen: () => void; onCheck: () => void }) {
  return (
    <div
      onClick={onOpen}
      className={`group relative cursor-pointer rounded-2xl border px-4 pb-4 pt-3 transition-colors duration-200 ${active ? "border-[#111] bg-white" : "border-transparent hover:border-[#E7E7E4] hover:bg-white"}`}
    >
      <div className={`absolute right-3 top-3 z-10 transition-opacity ${checked ? "opacity-100" : "opacity-0 group-hover:opacity-100"}`}>
        <Checkbox checked={checked} onChange={onCheck} />
      </div>
      <Key3D k={k} scale={0.92} depth={9} className="h-[110px]" />
      <div className="mt-2 text-center">
        <div className="truncate text-[14px] font-semibold tracking-[-0.01em] text-[#111]">{k.school}</div>
        <div className="mt-0.5 truncate font-mono text-[11px] text-[#71717A]">{k.key}</div>
      </div>
      <div className="mt-3 flex items-center justify-between gap-2 border-t border-[#E7E7E4] pt-3">
        <div className="flex items-center gap-2">
          <PlanPill plan={k.plan} />
          <span className="text-[11px] text-[#71717A]">{fmtDate(k.expires)}</span>
        </div>
        <StatusPill status={k.status} />
      </div>
    </div>
  );
}

// ================================================================
// PANNEAU DE DÉTAILS
// Occupe toute la hauteur de la colonne de droite : la scène 3D et la
// grille de métadonnées se répartissent l'espace disponible, et chaque
// métadonnée est une carte séparée (jamais collée aux autres).
// ================================================================

function DetailPanel({
  k, onClose, onCopy, onSuspend, onReactivate, onExport, onRevoke,
}: {
  k: ActivationKey | null;
  onClose: () => void;
  onCopy: (key: string) => void;
  onSuspend: (id: number) => void;
  onReactivate: (id: number) => void;
  onExport: (key: ActivationKey) => void;
  onRevoke: () => void;
}) {
  if (!k) return null;

  const pct = k.maxUses > 0 ? Math.min((k.uses / k.maxUses) * 100, 100) : 0;
  const protections = [
    { icon: I.chip, name: "Hardware Lock", on: k.hwLock },
    { icon: I.fingerp, name: "2FA TOTP", on: k.twoFa },
    { icon: I.network, name: "Restriction IP", on: k.ipRestrict },
  ];
  const sec = "mb-2 text-[11px] font-semibold uppercase tracking-[0.14em] text-[#A1A1AA]";
  const cellLabel = "text-[10px] uppercase tracking-[0.1em] text-[#A1A1AA]";
  const cellValue = "mt-0.5 truncate text-[13px] font-medium text-[#111]";
  const card = "rounded-xl border border-[#E7E7E4] bg-white";

  const infos: { l: string; v: string; mono?: boolean; span?: string }[] = [
    { l: "Plan", v: k.plan },
    { l: "Méthode", v: METHOD_LABELS[k.activationMethod] },
    { l: "Créée le", v: fmtDate(k.created) },
    { l: "Expiration", v: fmtDate(k.expires) },
    { l: "Dernier accès", v: k.lastUsed ? fmtDate(k.lastUsed) : "—" },
    { l: "Localisation", v: k.city || "—" },
    { l: "Révocations", v: String(k.revocations) },
    { l: "Fingerprint", v: k.fingerprint || "—", mono: true, span: "col-span-2" },
    { l: "Hash", v: k.hash || "—", mono: true, span: "col-span-3" },
  ];

  return (
    <aside className="flex max-h-[90vh] min-h-0 flex-col overflow-hidden rounded-2xl border border-[#E7E7E4] bg-white md:flex-row">
      {/* GAUCHE : photo avec la clé 3D, verticale */}
      <div className="relative flex shrink-0 flex-col items-center justify-between gap-4 overflow-hidden bg-[#F4F4F1] px-5 pb-5 pt-6 md:w-[280px]">
        <svg className="absolute inset-0 h-full w-full" aria-hidden>
          <defs>
            <pattern id="ka-hatch" width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
              <line x1="0" y1="0" x2="0" y2="14" stroke="#E4E4DF" strokeWidth="1" />
            </pattern>
          </defs>
          <rect width="100%" height="100%" fill="url(#ka-hatch)" />
        </svg>
        <div className="relative flex h-[250px] w-[100px] flex-1 items-center justify-center">
          <div className="shrink-0 rotate-90">
            <Key3D k={k} scale={1} depth={14} sway />
          </div>
        </div>
        <div className="relative w-full min-w-0 text-center">
          <h3 className="truncate text-[18px] font-semibold leading-tight tracking-[-0.025em] text-[#111]">{k.school}</h3>
          <div className="mt-1.5 flex items-center justify-center gap-2">
            <span className="truncate font-mono text-[11px] text-[#71717A]">{k.key}</span>
            <button className="shrink-0 cursor-pointer text-[#A1A1AA] transition-colors hover:text-[#111]" title="Copier la clé" onClick={() => onCopy(k.key)}><Ico d={I.copy} s={13} /></button>
          </div>
          <div className="mt-3 flex justify-center"><StatusPill status={k.status} /></div>
        </div>
      </div>

      {/* DROITE : détails, sans barre de défilement */}
      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        <div className="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto p-4 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
          <div className="flex shrink-0 items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-[0.16em] text-[#A1A1AA]">Détails de la clé</span>
            <button onClick={onClose} className={`${iconBtn} !h-7 !w-7`} aria-label="Fermer"><Ico d={I.close} s={14} /></button>
          </div>

          {/* Score + utilisation : deux cartes séparées */}
          <div className="grid shrink-0 grid-cols-2 gap-2">
            <div className={`${card} px-3.5 py-3`}>
              <div className={`${cellLabel} mb-1.5`}>Score sécurité</div>
              <SecurityScore score={k.secScore} />
            </div>
            <div className={`${card} px-3.5 py-3`}>
              <div className={`${cellLabel} mb-1.5`}>Utilisation</div>
              <div className="flex items-center gap-2">
                <div className="h-1 flex-1 overflow-hidden rounded-full bg-[#E7E7E4]"><div className="h-full rounded-full bg-[#111]" style={{ width: `${pct}%` }} /></div>
                <span className="text-[12px] font-semibold tabular-nums">{k.uses}/{k.maxUses}</span>
              </div>
            </div>
          </div>

          {/* Informations : cartes séparées */}
          <div className="shrink-0">
            <div className={sec}>Informations</div>
            <div className="grid grid-cols-3 gap-2">
              {infos.map((it) => (
                <div key={it.l} className={`${card} min-w-0 px-3 py-2 ${it.span || ""}`}>
                  <div className={cellLabel}>{it.l}</div>
                  <div className={`${cellValue} ${it.mono ? "font-mono text-[11px]" : ""}`} title={it.v}>{it.v}</div>
                </div>
              ))}
            </div>
          </div>

          {/* Protections */}
          <div className="shrink-0">
            <div className={sec}>Protections</div>
            <div className="grid grid-cols-3 gap-2">
              {protections.map((pr) => (
                <div key={pr.name} className={`flex items-center gap-2 rounded-xl border px-2.5 py-2 ${pr.on ? "border-[#111] text-[#111]" : "border-[#E7E7E4] text-[#A1A1AA]"}`}>
                  <Ico d={pr.icon} s={15} />
                  <div className="min-w-0">
                    <div className="truncate text-[11px] font-medium leading-tight">{pr.name}</div>
                    <div className="text-[10px] opacity-70">{pr.on ? "Actif" : "Inactif"}</div>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {/* Historique */}
          <div className="shrink-0">
            <div className={sec}>Historique d'activité</div>
            {k.events.length === 0 ? (
              <p className="text-[12px] text-[#A1A1AA]">Aucun événement enregistré.</p>
            ) : (
              k.events.slice(0, 2).map((e, i) => (
                <div className="flex gap-3 py-0.5" key={i}>
                  <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-[#111]" />
                  <div className="min-w-0 truncate text-[12px] text-[#52525B]">{e.event} <span className="font-mono text-[11px] text-[#A1A1AA]">· {e.time}</span></div>
                </div>
              ))
            )}
          </div>
        </div>

        {/* Actions */}
        <div className="flex shrink-0 gap-2 border-t border-[#E7E7E4] bg-white p-3">
          {k.status === "active" && <button className={`${btnLight} flex-1`} onClick={() => onSuspend(k.id)}><Ico d={I.ban} s={14} /> Suspendre</button>}
          {k.status === "suspended" && <button className={`${btnDark} flex-1`} onClick={() => onReactivate(k.id)}><Ico d={I.check} s={14} /> Réactiver</button>}
          <button className={`${k.status === "active" || k.status === "suspended" ? btnLight : btnDark} flex-1`} onClick={() => onExport(k)}><Ico d={I.download} s={14} /> Exporter .licpkg</button>
          <button className={`${iconBtn} !h-9 !w-9 !rounded-[10px]`} title="Révoquer définitivement" onClick={onRevoke}><Ico d={I.trash} s={14} /></button>
        </div>
      </div>
    </aside>
  );
}

// ================================================================
// COMPOSANT PRINCIPAL
// ================================================================

export default function CleActivation({ onNotify }: CleActivationProps) {
  const notify = onNotify || ((message: string, type: string) => console.log(message, type));

  // États
  const [keys, setKeys] = useState<ActivationKey[]>([]);
  const [loading, setLoading] = useState<boolean>(true);
  const [search, setSearch] = useState<string>("");
  const [filterStatus, setFilterStatus] = useState<string>("all");
  const [filterPlan, setFilterPlan] = useState<string>("all");
  const [filterMethod, setFilterMethod] = useState<string>("all");
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [detailId, setDetailId] = useState<number | null>(null);
  const [modal, setModal] = useState<string | null>(null);
  const [previewKey, setPreviewKey] = useState<string>(genKey());
  const [toast, setToast] = useState<Toast | null>(null);

  // États pour les offres
  const [offres, setOffres] = useState<Offre[]>([]);
  const [offresLoading, setOffresLoading] = useState<boolean>(true);

  // ✅ État pour les plans disponibles
  const [availablePlans, setAvailablePlans] = useState<string[]>([]);

  // ✅ État pour les données du formulaire d'établissement
  const [etablissementData, setEtablissementData] = useState<EtablissementInfo | null>(null);
  const [isEtablissementStep, setIsEtablissementStep] = useState(false);

  // ✅ Clé pour forcer la réinitialisation du formulaire EtablissementForm
  const [etablissementFormKey, setEtablissementFormKey] = useState<number>(0);

  // ✅ Formulaire de génération
  const [form, setForm] = useState<KeyForm>({
    school: "",
    offre_id: "",
    plan: "Basic",
    hwLock: true,
    twoFa: true,
    ipRestrict: false,
    ipRange: "",
    autoRevoke: false,
    activationMethod: "online",
    note: ""
  });

  // ✅ DATE CALCULÉE PAR LE BACKEND
  const [calculatedExpiry, setCalculatedExpiry] = useState<string | null>(null);
  const [calculatedDays, setCalculatedDays] = useState<number | null>(null);

  // La clé affichée à droite est toujours lue depuis la liste (reste à jour après chaque action)
  const detailKey = keys.find(k => k.id === detailId) || null;

  // Charger les données au démarrage
  useEffect(() => {
    loadLicences();
    loadOffres();
  }, []);

  // Échap ferme le modal de détails
  useEffect(() => {
    if (detailId === null || modal !== null) return;
    const h = (e: KeyboardEvent) => { if (e.key === "Escape") setDetailId(null); };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [detailId, modal]);

  // Charger les licences
  const loadLicences = async () => {
    try {
      setLoading(true);
      const result = await invoke<RawActivationKey[]>('get_all_licences');
      console.log('📋 Licences chargées:', result);
      setKeys(Array.isArray(result) ? result.map(mapActivationKey) : []);
    } catch (error) {
      console.error('❌ Erreur de chargement:', error);
      showToast('❌ Erreur de chargement des licences', 'red');
      setKeys([]);
    } finally {
      setLoading(false);
    }
  };

  // ✅ Charger les offres
  const loadOffres = async () => {
    try {
      setOffresLoading(true);
      const result = await invoke<{ success: boolean; data: Offre[] }>('get_offres_publiques');
      if (result && result.success && result.data && result.data.length > 0) {
        setOffres(result.data);
        const plans = result.data
          .map(o => o.nom)
          .filter((v, i, a) => a.indexOf(v) === i);
        setAvailablePlans(plans);
        if (plans.length > 0) {
          setForm(prev => ({
            ...prev,
            offre_id: result.data[0].offre_id,
            plan: plans[0]
          }));
        }
      } else {
        setOffres([]);
        setAvailablePlans([]);
      }
    } catch (error) {
      console.error('❌ Erreur de chargement des offres:', error);
      showToast('❌ Erreur de chargement des offres', 'red');
      setOffres([]);
      setAvailablePlans([]);
    } finally {
      setOffresLoading(false);
    }
  };

  function showToast(msg: string, type: Toast["type"] = "green"): void {
    setToast({ msg, type });
    setTimeout(() => setToast(null), 3000);
    notify(msg, type);
  }

  // ✅ Fonction pour réinitialiser le formulaire d'établissement
  const resetEtablissementForm = () => {
    setEtablissementData(null);
    setEtablissementFormKey(prev => prev + 1); // Force le re-rendu du formulaire
    setIsEtablissementStep(false);
  };

  // EXPORT vers fichier .licpkg
  const handleExportToFile = async (key: ActivationKey) => {
    try {
      showToast(`Export de ${key.key} en cours...`, "blue");

      const result = await invoke<LicenceFile>('export_licence_key', {
        licenceId: key.id
      });

      const blob = new Blob([JSON.stringify(result, null, 2)], {
        type: 'application/json',
      });

      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = `licence_${result.licence_key}.licpkg`;
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      URL.revokeObjectURL(url);

      showToast(`✅ Licence exportée: ${result.licence_key}`, "green");
    } catch (error) {
      console.error('Erreur d\'export:', error);
      showToast(`❌ Erreur d'export: ${error}`, "red");
    }
  };

  // ✅ CRÉER une licence avec normalisation des valeurs
  const handleGenerateWithEtablissement = async (etablissement: EtablissementInfo) => {
    try {
      if (!form.offre_id) {
        showToast('❌ Veuillez sélectionner une offre', 'red');
        return;
      }

      showToast('Création de la licence...', 'blue');

      // ✅ Normaliser les valeurs de l'établissement avant envoi
      const normalizedEtablissement = normalizeEtablissementInfo(etablissement);

      const result = await invoke<any>('create_licence', {
        data: {
          school_name: normalizedEtablissement.nom,
          plan: form.plan,
          offre_id: form.offre_id,
          hw_lock: form.hwLock,
          two_fa: form.twoFa,
          ip_restrict: form.ipRestrict,
          ip_range: form.ipRange,
          activation_method: form.activationMethod,
          note: form.note || "Générée depuis l'interface",
          etablissement: normalizedEtablissement
        }
      });

      console.log('✅ Licence créée:', result);

      // ⚠️ Le backend peut répondre avec un invoke() résolu tout en signalant
      // un échec via `success: false` — ne jamais l'ignorer.
      if (result.success === false) {
        showToast(`❌ ${result.error || 'Échec de la création de la licence'}`, 'red');
        return;
      }

      // ✅ RÉCUPÉRER LA DATE CALCULÉE PAR LE BACKEND
      if (result.expires_at) {
        setCalculatedExpiry(result.expires_at);
        setCalculatedDays(result.days);
        console.log('📅 Date d\'expiration calculée:', result.expires_at);
        console.log('📅 Jours:', result.days);
      }

      // ⚠️ Licence créée localement mais synchronisation Djedje échouée :
      // `success: true` MAIS `djedje_sync_error` non nul → ne pas afficher un succès normal.
      if (result.djedje_sync_error) {
        showToast(`⚠️ Licence créée, mais PAS synchronisée avec Djedje : ${result.djedje_sync_error}`, 'amber');
      } else if (result.expires_at) {
        showToast(`✅ Licence générée - Expire le ${new Date(result.expires_at).toLocaleDateString('fr-FR')}`, 'green');
      } else {
        showToast('✅ Licence générée avec succès', 'green');
      }

      // ✅ RÉINITIALISER LE FORMULAIRE
      resetEtablissementForm();
      setModal(null);

      // ✅ Réinitialiser l'aperçu de la clé
      setPreviewKey(genKey());

      await loadLicences();

    } catch (error) {
      console.error('❌ Erreur de création:', error);
      showToast(`❌ Erreur: ${error}`, 'red');
    }
  };

  // Filtrer les clés
  const filtered = Array.isArray(keys) ? keys.filter(k => {
    const q = search.toLowerCase();
    return (!q || k.school.toLowerCase().includes(q) || k.key.toLowerCase().includes(q) || k.fingerprint.includes(q))
      && (filterStatus === "all" || k.status === filterStatus)
      && (filterPlan === "all" || k.plan === filterPlan)
      && (filterMethod === "all" || k.activationMethod === filterMethod);
  }) : [];

  function toggleSelect(id: number): void {
    setSelected(s => {
      const n = new Set(s);
      n.has(id) ? n.delete(id) : n.add(id);
      return n;
    });
  }

  function handleSuspend(id: number): void {
    setKeys(k => k.map(x => x.id === id ? { ...x, status: "suspended" } : x));
    showToast("Clé suspendue", "amber");
  }

  function handleReactivate(id: number): void {
    setKeys(k => k.map(x => x.id === id ? { ...x, status: "active" } : x));
    showToast("Clé réactivée", "green");
  }

  function confirmRevoke(): void {
    if (detailKey) {
      setKeys(k => k.map(x => x.id === detailKey.id ? { ...x, status: "revoked" } : x));
      showToast("Clé révoquée", "red");
      setModal(null);
      setDetailId(null);
    }
  }

  function handleCopy(key: string): void {
    navigator.clipboard?.writeText(key);
    showToast("Clé copiée", "green");
  }

  const total = Array.isArray(keys) ? keys.length : 0;
  const stats = {
    total,
    active: keys.filter(k => k.status === "active").length,
    expired: keys.filter(k => k.status === "expired").length,
    suspended: keys.filter(k => k.status === "suspended" || k.status === "revoked").length,
    secAvg: total > 0 ? Math.round(keys.reduce((s, k) => s + k.secScore, 0) / total) : 0
  };

  const securityOptions: SecurityOption[] = [
    { key: "hwLock", icon: I.chip, name: "Hardware Lock", desc: "Lie la clé à l'empreinte BIOS/UUID" },
    { key: "twoFa", icon: I.fingerp, name: "2FA TOTP", desc: "Authentification obligatoire à chaque activation" },
    { key: "ipRestrict", icon: I.network, name: "Restriction IP", desc: "Limite l'accès à une plage IP définie" },
    { key: "autoRevoke", icon: I.warn, name: "Révocation auto", desc: "Révoque si détection de clonage ou anomalie" }
  ];

  const statItems = [
    { label: "Total", val: stats.total },
    { label: "Actives", val: stats.active },
    { label: "Expirées", val: stats.expired },
    { label: "Suspendues", val: stats.suspended },
    { label: "Score sécu. moy.", val: stats.secAvg },
  ];

  const auditItems = [
    { label: "Score global", val: `${stats.secAvg}/100` },
    { label: "HW Lock actif", val: `${keys.filter(k => k.hwLock).length}/${stats.total}` },
    { label: "2FA actif", val: `${keys.filter(k => k.twoFa).length}/${stats.total}` },
  ];

  const chips: { k: string; l: string }[] = [
    { k: "all", l: "Toutes" },
    { k: "active", l: "Actives" },
    { k: "expired", l: "Expirées" },
    { k: "suspended", l: "Suspendues" },
    { k: "revoked", l: "Révoquées" },
  ];
  const countBy = (s: string) => (s === "all" ? total : keys.filter(k => k.status === s).length);

  const planOptions = [{ value: "all", label: "Tous plans" }, ...availablePlans.map(p => ({ value: p, label: p }))];
  const methodOptions = [
    { value: "all", label: "Toutes méthodes" },
    { value: "online", label: "En ligne" },
    { value: "usb", label: "Clé USB" },
    { value: "file", label: "Fichier" },
  ];

  if (loading) {
    return (
      <div className="flex items-center justify-center py-20">
        <div className="flex flex-col items-center gap-4">
          <div className="h-8 w-8 animate-spin rounded-full border-2 border-[#111] border-t-transparent" />
          <p className="text-[13px] text-[#71717A]">Chargement des licences...</p>
        </div>
      </div>
    );
  }

  const darkModal = isEtablissementStep; // EtablissementForm n'est pas encore passé en clair : on lui garde un fond sombre lisible

  return (
    <div className="flex h-full min-h-[520px] flex-col gap-4 text-[13px] text-[#111]">
      <style>{`
        @keyframes kaSway {
          from { transform: scale(var(--s)) rotateX(-12deg) rotateY(-44deg) rotateZ(-8deg); }
          to   { transform: scale(var(--s)) rotateX(-12deg) rotateY(-8deg)  rotateZ(-8deg); }
        }
        @keyframes kaFadeIn { from { opacity: 0; } to { opacity: 1; } }
        @keyframes kaSlideUp { from { opacity: 0; transform: translateY(14px); } to { opacity: 1; transform: translateY(0); } }
        .ka-sway { animation: kaSway 4.5s ease-in-out infinite alternate; }
        @media (prefers-reduced-motion: reduce) { .ka-sway { animation: none; } }
      `}</style>

      {/* EN-TÊTE */}
      <div className="flex shrink-0 flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[28px] font-semibold leading-none tracking-[-0.035em]">Clés d'activation</h2>
          <p className="mt-2 text-[13px] text-[#71717A]">{total} clés enregistrées · {stats.active} actives</p>
        </div>
        <div className="flex gap-2">
          <button className={btnLight} onClick={() => setModal("audit")}><Ico d={I.shield} s={14} /> Audit sécurité</button>
          <button className={btnLight} onClick={() => showToast("Export CSV…", "blue")}><Ico d={I.export} s={14} /> Exporter</button>
          <button
            className={btnDark}
            onClick={() => {
              setPreviewKey(genKey());
              // ✅ Réinitialiser le formulaire avant d'ouvrir le modal
              resetEtablissementForm();
              setModal("generate");
            }}
          >
            <Ico d={I.plus} s={14} /> Générer une clé
          </button>
        </div>
      </div>

      {/* STATS : cartes séparées */}
      <div className="grid shrink-0 grid-cols-5 gap-3 max-[900px]:grid-cols-3 max-[640px]:grid-cols-2">
        {statItems.map((s) => (
          <div key={s.label} className="rounded-2xl border border-[#E7E7E4] bg-white px-5 py-3.5">
            <div className="text-[11px] font-medium text-[#71717A]">{s.label}</div>
            <div className="mt-1 text-[24px] font-semibold leading-none tracking-[-0.03em] tabular-nums">{s.val}</div>
          </div>
        ))}
      </div>

      {/* BARRE D'OUTILS */}
      <div className="relative z-20 flex shrink-0 flex-wrap items-center gap-2.5">
        <div className="flex min-w-[220px] flex-1 items-center gap-2.5 rounded-[10px] border border-[#E7E7E4] bg-white px-3.5 py-2 transition-colors focus-within:border-[#111] sm:max-w-[300px]">
          <span className="text-[#A1A1AA]"><Ico d={I.search} s={15} /></span>
          <input
            placeholder="Clé, établissement, fingerprint…"
            value={search}
            onChange={e => setSearch(e.target.value)}
            className="w-full border-none bg-transparent text-[13px] text-[#111] outline-none placeholder:text-[#A1A1AA]"
          />
        </div>
        <div className="flex flex-wrap gap-1.5">
          {chips.map(c => (
            <button
              key={c.k}
              onClick={() => setFilterStatus(c.k)}
              className={`inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border px-3 text-[13px] font-medium transition-colors ${filterStatus === c.k ? "border-[#111] bg-[#111] text-white" : "border-[#E7E7E4] bg-white text-[#52525B] hover:border-[#CFCFCA]"}`}
            >
              {c.l}
              <span className={`text-[11px] tabular-nums ${filterStatus === c.k ? "text-white/60" : "text-[#A1A1AA]"}`}>{countBy(c.k)}</span>
            </button>
          ))}
        </div>
        <SelectBox value={filterPlan} onChange={setFilterPlan} options={planOptions} />
        <SelectBox value={filterMethod} onChange={setFilterMethod} options={methodOptions} />
      </div>

      {/* SÉLECTION MULTIPLE */}
      {selected.size > 0 && (
        <div className="flex shrink-0 flex-wrap items-center gap-2 rounded-xl border border-[#111] bg-white px-4 py-2 text-[13px]">
          <span className="font-semibold">{selected.size} sélectionnée{selected.size > 1 ? "s" : ""}</span>
          <div className="mx-1 h-4 w-px bg-[#E7E7E4]" />
          <button className={`${btnLight} !h-8 !px-3`} onClick={() => { selected.forEach(id => handleSuspend(id)); setSelected(new Set()); }}><Ico d={I.ban} s={13} /> Suspendre</button>
          <button className={`${btnLight} !h-8 !px-3`} onClick={() => { selected.forEach(id => setKeys(k => k.map(x => x.id === id ? { ...x, status: "revoked" } : x))); showToast(`${selected.size} clé(s) révoquées`, "red"); setSelected(new Set()); }}><Ico d={I.trash} s={13} /> Révoquer</button>
          <button className={`${btnLight} !h-8 !px-3`} onClick={() => showToast("Export sélection…", "blue")}><Ico d={I.export} s={13} /> Exporter</button>
          <div className="flex-1" />
          <button className={`${btnLight} !h-8 !px-3`} onClick={() => setSelected(new Set())}><Ico d={I.close} s={13} /> Désélectionner</button>
        </div>
      )}

      {/* LISTE DES CLÉS */}
      <div className="min-h-0 flex-1">
        {filtered.length === 0 ? (
          <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-[#CFCFCA] bg-white py-16">
            <span className="mb-3 flex h-10 w-10 items-center justify-center rounded-xl border border-[#E7E7E4] text-[#A1A1AA]"><Ico d={I.search} s={18} /></span>
            <p className="text-[14px] font-medium">Aucune clé trouvée</p>
            <p className="mt-1 text-[12px] text-[#71717A]">Modifiez vos filtres ou générez une nouvelle clé.</p>
          </div>
        ) : (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-2 pb-1">
            {filtered.map(k => (
              <KeyTile
                key={k.id}
                k={k}
                active={k.id === detailId}
                checked={selected.has(k.id)}
                onOpen={() => setDetailId(k.id)}
                onCheck={() => toggleSelect(k.id)}
              />
            ))}
          </div>
        )}
      </div>

      {/* MODAL DÉTAILS DE LA CLÉ (centré à l'écran) */}
      {detailKey && (
        <div className="fixed inset-0 z-[1000] flex items-center justify-center bg-black/40 p-5 animate-[kaFadeIn_0.2s]" onClick={e => e.target === e.currentTarget && setDetailId(null)}>
          <div className="flex max-h-[90vh] w-full max-w-[880px] flex-col animate-[kaSlideUp_0.25s_ease]">
            <DetailPanel
              k={detailKey}
              onClose={() => setDetailId(null)}
              onCopy={handleCopy}
              onSuspend={handleSuspend}
              onReactivate={handleReactivate}
              onExport={handleExportToFile}
              onRevoke={() => setModal("revoke")}
            />
          </div>
        </div>
      )}

      {/* MODAL GÉNÉRER - AVEC FORMULAIRE ÉTABLISSEMENT RÉINITIALISABLE */}
      {modal === "generate" && (
        <div className="fixed inset-0 z-[1000] flex items-center justify-center bg-black/40 p-5 animate-[kaFadeIn_0.2s]" onClick={e => e.target === e.currentTarget && setModal(null)}>
          <div className={`max-h-[90vh] w-full max-w-[600px] overflow-y-auto rounded-2xl border animate-[kaSlideUp_0.25s_ease] ${darkModal ? "border-[#30363d] bg-[#0d1117] text-[#e6edf3]" : "border-[#E7E7E4] bg-white text-[#111]"}`}>
            <div className={`sticky top-0 z-10 flex items-center justify-between border-b p-5 pb-4 ${darkModal ? "border-[#21262d] bg-[#0d1117]" : "border-[#E7E7E4] bg-white"}`}>
              <div className="flex items-center gap-2.5">
                <span className={`flex h-8 w-8 items-center justify-center rounded-lg border ${darkModal ? "border-[#30363d] text-[#e6edf3]" : "border-[#E7E7E4] text-[#52525B]"}`}><Ico d={I.key} s={15} /></span>
                <span className="text-[15px] font-semibold">
                  {isEtablissementStep ? "Informations de l'établissement" : "Générer une clé d'activation"}
                </span>
              </div>
              <button className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg border-none bg-transparent opacity-60 transition-opacity hover:opacity-100" onClick={() => { setModal(null); resetEtablissementForm(); }}>
                <Ico d={I.close} s={15} />
              </button>
            </div>

            <div className="p-5">
              {!isEtablissementStep ? (
                <>
                  <div className="mb-4 rounded-xl border border-[#E7E7E4] bg-[#F4F4F5] p-3">
                    <p className="flex items-start gap-2 text-[12px] text-[#52525B]">
                      <FiAlertCircle className="mt-0.5 shrink-0" size={14} />
                      <span>Les informations de l'établissement seront saisies à l'étape suivante.</span>
                    </p>
                  </div>

                  {/* Offre */}
                  <div className="mb-4">
                    <div className={label}><Ico d={I.globe} s={12} /> Offre</div>
                    <select
                      className={`${field} cursor-pointer`}
                      value={form.offre_id}
                      onChange={e => {
                        const offreId = e.target.value;
                        const selectedOffre = offres.find(o => o.offre_id === offreId);
                        setForm({ ...form, offre_id: offreId, plan: selectedOffre?.nom || form.plan });
                      }}
                      disabled={offresLoading}
                    >
                      {offresLoading ? (
                        <option value="">Chargement des offres...</option>
                      ) : offres.length === 0 ? (
                        <option value="">Aucune offre disponible</option>
                      ) : (
                        offres.map(offre => (
                          <option key={offre.offre_id} value={offre.offre_id}>
                            {offre.nom} — {offre.prix} {offre.devise}/{offre.duree}
                          </option>
                        ))
                      )}
                    </select>
                  </div>

                  {/* ✅ Date d'expiration */}
                  <div className="mb-4">
                    <div className={label}><Ico d={I.clock} s={12} /> Date d'expiration</div>
                    <div className="flex items-center justify-between rounded-[10px] border border-[#E7E7E4] bg-[#F4F4F5] px-3 py-2.5 font-mono text-[12px] text-[#52525B]">
                      <span>
                        {calculatedExpiry
                          ? new Date(calculatedExpiry).toLocaleDateString('fr-FR', { day: '2-digit', month: '2-digit', year: 'numeric' })
                          : "⚡ Calculée automatiquement par le serveur"}
                      </span>
                      <span className="text-[11px] text-[#A1A1AA]">{calculatedDays ? `+${calculatedDays} jours` : ""}</span>
                    </div>
                    <div className="mt-1 text-[11px] text-[#A1A1AA]">⚡ Calculée automatiquement selon la durée de l'offre</div>
                  </div>

                  {/* Méthode d'activation */}
                  <div className="mb-4">
                    <div className={label}>Méthode d'activation</div>
                    <select
                      className={`${field} cursor-pointer`}
                      value={form.activationMethod}
                      onChange={e => setForm({ ...form, activationMethod: e.target.value as KeyForm["activationMethod"] })}
                    >
                      <option value="online">En ligne</option>
                      <option value="usb">Clé USB</option>
                      <option value="file">Fichier .licpkg</option>
                    </select>
                  </div>

                  {/* Sécurité avancée */}
                  <div className="mb-4">
                    <div className={label}><Ico d={I.shield} s={12} /> Sécurité avancée</div>
                    <div className="mt-1 flex flex-col gap-1.5">
                      {securityOptions.map(opt => (
                        <div
                          key={opt.key}
                          className={`flex cursor-pointer select-none items-center justify-between rounded-xl border p-3 transition-colors ${form[opt.key] ? "border-[#111] bg-white" : "border-[#E7E7E4] bg-white hover:border-[#CFCFCA]"}`}
                          onClick={() => setForm(f => ({ ...f, [opt.key]: !f[opt.key] }))}
                        >
                          <div className="flex items-center gap-3">
                            <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-[#E7E7E4] text-[#52525B]"><Ico d={opt.icon} s={15} /></span>
                            <div>
                              <div className="text-[13px] font-medium">{opt.name}</div>
                              <div className="mt-0.5 text-[11px] text-[#71717A]">{opt.desc}</div>
                            </div>
                          </div>
                          <Toggle on={form[opt.key]} />
                        </div>
                      ))}
                    </div>

                    {/* ✅ Champ IP Range */}
                    {form.ipRestrict && (
                      <div className="mt-3">
                        <div className={label}><Ico d={I.network} s={12} /> Plage IP autorisée</div>
                        <input
                          className={field}
                          type="text"
                          placeholder="192.168.1.0/24"
                          value={form.ipRange}
                          onChange={e => setForm({ ...form, ipRange: e.target.value })}
                        />
                        <div className="mt-1 text-[11px] text-[#A1A1AA]">Format: IP seule (192.168.1.100) ou CIDR (192.168.1.0/24)</div>
                      </div>
                    )}
                  </div>

                  {/* Aperçu de la clé */}
                  <div className="mb-4">
                    <div className={label}><Ico d={I.hash} s={12} /> Aperçu de la clé</div>
                    <div className="flex items-center justify-between rounded-[10px] border border-[#E7E7E4] bg-[#F4F4F5] px-3 py-2.5">
                      <span className="font-mono text-[13px] tracking-[0.5px] text-[#111]">{previewKey}</span>
                      <button className="flex cursor-pointer items-center border-none bg-transparent text-[#71717A] transition-colors hover:text-[#111]" onClick={() => setPreviewKey(genKey())}>
                        <Ico d={I.refresh} s={15} />
                      </button>
                    </div>
                  </div>

                  {/* Note interne */}
                  <div>
                    <div className={label}>Note interne (optionnel)</div>
                    <textarea
                      className={`${field} min-h-[60px] resize-y`}
                      rows={2}
                      placeholder="Remarque, contexte, référence commande…"
                      value={form.note}
                      onChange={e => setForm({ ...form, note: e.target.value })}
                    />
                  </div>
                </>
              ) : (
                // ✅ EtablissementForm avec la clé pour forcer la réinitialisation
                <EtablissementForm
                  key={etablissementFormKey}
                  resetKey={etablissementFormKey}
                  initialData={etablissementData || undefined}
                  onComplete={handleGenerateWithEtablissement}
                  onBack={() => setIsEtablissementStep(false)}
                  isLoading={false}
                />
              )}
            </div>

            {/* Actions */}
            {!isEtablissementStep && (
              <div className="sticky bottom-0 flex justify-end gap-2 border-t border-[#E7E7E4] bg-white p-4 pt-3">
                <button className={btnLight} onClick={() => { setModal(null); resetEtablissementForm(); }}>Annuler</button>
                <button
                  className={btnDark}
                  onClick={() => {
                    // ✅ Réinitialiser les données de l'établissement avant d'aller à l'étape suivante
                    setEtablissementData(null);
                    setEtablissementFormKey(prev => prev + 1);
                    setIsEtablissementStep(true);
                  }}
                  disabled={!form.offre_id}
                >
                  <Ico d={I.plus} s={14} /> Suivant - Infos établissement
                </button>
              </div>
            )}
          </div>
        </div>
      )}

      {/* MODAL RÉVOQUER */}
      {modal === "revoke" && (
        <div className="fixed inset-0 z-[1000] flex items-center justify-center bg-black/40 p-5 animate-[kaFadeIn_0.2s]" onClick={e => e.target === e.currentTarget && setModal(null)}>
          <div className="w-full max-w-[420px] rounded-2xl border border-[#E7E7E4] bg-white animate-[kaSlideUp_0.25s_ease]">
            <div className="flex items-center justify-between border-b border-[#E7E7E4] p-5 pb-4">
              <div className="flex items-center gap-2.5">
                <span className="flex h-8 w-8 items-center justify-center rounded-lg bg-[#111] text-white"><Ico d={I.warn} s={15} /></span>
                <span className="text-[15px] font-semibold">Confirmer la révocation</span>
              </div>
              <button className="flex h-7 w-7 cursor-pointer items-center justify-center border-none bg-transparent text-[#A1A1AA] transition-colors hover:text-[#111]" onClick={() => setModal(null)}><Ico d={I.close} s={15} /></button>
            </div>
            <div className="max-h-[70vh] overflow-y-auto p-5 pb-4">
              <div className="mb-4 rounded-xl border border-[#111] p-3">
                <div className="mb-1 text-[13px] font-semibold">Action irréversible</div>
                <div className="text-[12px] text-[#52525B]">La clé <span className="font-mono">{detailKey?.key}</span> sera révoquée.</div>
              </div>
              <div className={label}>Raison</div>
              <select className={`${field} cursor-pointer`}>
                <option>Non-paiement</option><option>Abus détecté</option><option>Clé compromise</option><option>Résiliation client</option><option>Autre</option>
              </select>
            </div>
            <div className="flex justify-end gap-2 border-t border-[#E7E7E4] p-4 pt-3">
              <button className={btnLight} onClick={() => setModal(null)}>Annuler</button>
              <button className={btnDark} onClick={confirmRevoke}><Ico d={I.trash} s={14} /> Révoquer</button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL AUDIT */}
      {modal === "audit" && (
        <div className="fixed inset-0 z-[1000] flex items-center justify-center bg-black/40 p-5 animate-[kaFadeIn_0.2s]" onClick={e => e.target === e.currentTarget && setModal(null)}>
          <div className="w-full max-w-[540px] rounded-2xl border border-[#E7E7E4] bg-white animate-[kaSlideUp_0.25s_ease]">
            <div className="flex items-center justify-between border-b border-[#E7E7E4] p-5 pb-4">
              <div className="flex items-center gap-2.5">
                <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-[#E7E7E4] text-[#52525B]"><Ico d={I.shield} s={15} /></span>
                <span className="text-[15px] font-semibold">Audit sécurité</span>
              </div>
              <button className="flex h-7 w-7 cursor-pointer items-center justify-center border-none bg-transparent text-[#A1A1AA] transition-colors hover:text-[#111]" onClick={() => setModal(null)}><Ico d={I.close} s={15} /></button>
            </div>
            <div className="max-h-[70vh] overflow-y-auto p-5 pb-4">
              <div className="mb-5 grid grid-cols-3 gap-2">
                {auditItems.map(s => (
                  <div key={s.label} className="rounded-xl border border-[#E7E7E4] p-3.5">
                    <div className="mb-1.5 text-[11px] font-medium text-[#71717A]">{s.label}</div>
                    <div className="text-[22px] font-semibold tracking-[-0.02em]">{s.val}</div>
                  </div>
                ))}
              </div>
              <div className="rounded-xl border border-[#E7E7E4]">
                {keys.map((k, i) => (
                  <div key={k.id} className={`flex items-center gap-3 p-3 ${i < keys.length - 1 ? "border-b border-[#E7E7E4]" : ""}`}>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[13px] font-medium">{k.school}</div>
                      <div className="font-mono text-[11px] text-[#71717A]">{k.key}</div>
                    </div>
                    <div className="flex gap-1.5 text-[#111]">
                      <span style={{ opacity: k.hwLock ? 1 : 0.2 }}><Ico d={I.chip} s={13} /></span>
                      <span style={{ opacity: k.twoFa ? 1 : 0.2 }}><Ico d={I.fingerp} s={13} /></span>
                      <span style={{ opacity: k.ipRestrict ? 1 : 0.2 }}><Ico d={I.lock} s={13} /></span>
                    </div>
                    <SecurityScore score={k.secScore} />
                  </div>
                ))}
              </div>
            </div>
            <div className="flex justify-end gap-2 border-t border-[#E7E7E4] p-4 pt-3">
              <button className={btnLight} onClick={() => setModal(null)}>Fermer</button>
            </div>
          </div>
        </div>
      )}

      {/* TOAST */}
      {toast && (
        <div className="fixed bottom-6 right-6 z-[9999] flex min-w-[280px] items-center gap-2.5 rounded-xl bg-[#111] px-4 py-3 text-[13px] text-white animate-[kaSlideUp_0.25s_ease]">
          <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-white" />
          {toast.msg}
        </div>
      )}
    </div>
  );
}