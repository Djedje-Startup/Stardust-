// frontend/src/components/Offres.tsx
import { useState, useEffect } from "react";
import { invoke } from '@tauri-apps/api/core';

// ================================================================
// TYPES
// ================================================================

interface Offre {
  offre_id: string;
  code: string;
  nom: string;
  description?: string;
  statut: "ACTIF" | "INACTIF";
  duree: "MENSUEL" | "TRIMESTRIEL" | "SEMESTRIEL" | "ANNUEL" | "A_VIE";
  prix: number;
  devise: string;
  prix_original?: number;
  reduction_pourcentage?: number;
  essai_gratuit: boolean;
  duree_essai_jours?: number;
  fonctionnalites?: any;
  renouvellement_automatique: boolean;
  grace_period_jours: number;
  icon?: string;
  couleur?: string;
  ordre_affichage: number;
  est_populaire: boolean;
  est_meilleur_rapport: boolean;
  nombre_abonnes: number;
  total_revenu: number;
  created_at: string;
  updated_at: string;
}

interface CreateOffreRequest {
  code: string;
  nom: string;
  description?: string;
  duree: string;
  prix: number;
  devise?: string;
  prix_original?: number;
  reduction_pourcentage?: number;
  fonctionnalites?: any;
  renouvellement_automatique?: boolean;
  grace_period_jours?: number;
  icon?: string;
  couleur?: string;
  ordre_affichage?: number;
  est_populaire?: boolean;
  est_meilleur_rapport?: boolean;
}

interface UpdateOffreRequest {
  nom?: string;
  description?: string;
  statut?: string;
  prix?: number;
  prix_original?: number;
  reduction_pourcentage?: number;
  fonctionnalites?: any;
  renouvellement_automatique?: boolean;
  grace_period_jours?: number;
  icon?: string;
  couleur?: string;
  ordre_affichage?: number;
  est_populaire?: boolean;
  est_meilleur_rapport?: boolean;
}

interface Toast {
  msg: string;
  type: "green" | "red" | "amber" | "blue";
}

interface IcoProps {
  d: string;
  s?: number;
  sw?: number;
}

// ================================================================
// ICONS
// ================================================================

const Ico = ({ d, s = 14, sw = 1.5 }: IcoProps) => (
  <svg width={s} height={s} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={sw} strokeLinecap="round" strokeLinejoin="round">
    <path d={d} />
  </svg>
);

const I = {
  plus:   "M12 5v14M5 12h14",
  search: "M21 21l-6-6m2-5a7 7 0 1 1-14 0 7 7 0 0 1 14 0z",
  close:  "M18 6L6 18M6 6l12 12",
  check:  "M20 6L9 17l-5-5",
  edit:   "M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z",
  trash:  "M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2",
  eye:    "M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
  tag:    "M20.59 13.41l-7.17 7.17a2 2 0 0 1-2.83 0L2 12V2h10l8.59 8.59a2 2 0 0 1 0 2.82zM7 7h.01",
  users:  "M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2M23 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75",
  dollar: "M12 2v20M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6",
  star:   "M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z",
};

const DUREES: Record<string, string> = {
  MENSUEL: "Mensuel", TRIMESTRIEL: "Trimestriel", SEMESTRIEL: "Semestriel", ANNUEL: "Annuel", A_VIE: "À vie",
};

// ================================================================
// STYLES PARTAGÉS (noir & blanc)
// ================================================================

const INK = "#0a0a0a";
const labelCls = "text-[10px] font-semibold tracking-[1.2px] uppercase text-[#71717A] mb-1.5";
const inputCls = "w-full bg-white border border-[#E7E7E4] rounded-md px-3 py-2 text-[13px] text-[#0a0a0a] outline-none transition-colors focus:border-[#0a0a0a] placeholder:text-[#A1A1AA]";
const btnGhost = "inline-flex items-center justify-center gap-1.5 h-[34px] px-3.5 rounded-md text-xs font-medium cursor-pointer transition-all duration-150 bg-white border border-[#E7E7E4] text-[#0a0a0a] hover:border-[#CFCFCA]";
const btnDark = "inline-flex items-center justify-center gap-1.5 h-[34px] px-4 rounded-md text-xs font-medium cursor-pointer transition-all duration-150 bg-[#0a0a0a] text-white hover:bg-[#2a2a2a]";

// ================================================================
// TAG 3D (icône de l'onglet Offres, extrudée)
// ================================================================

const TAG_PATH = "M20.59 13.41l-7.17 7.17a2 2 0 0 1-2.83 0L2 12V2h10l8.59 8.59a2 2 0 0 1 0 2.82z";

function Tag3D({ inv, size = 112 }: { inv?: boolean; size?: number }) {
  const face = inv ? "#f5f5f0" : "#0a0a0a";
  const side = inv ? "#71717A" : "#3a3a3a";
  const hole = inv ? "#0a0a0a" : "#ffffff";
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" style={{ filter: "drop-shadow(0 14px 12px rgba(0,0,0,0.28))", transform: "translateZ(40px)" }}>
      {[5, 4, 3, 2, 1].map(i => (
        <path key={i} d={TAG_PATH} fill={side} transform={`translate(${i * 0.28} ${i * 0.34})`} />
      ))}
      <path d={TAG_PATH} fill={face} />
      <path d="M12 2l8.59 8.59a2 2 0 0 1 .5 .8L9 3z" fill="#ffffff" opacity={inv ? 0.0 : 0.14} />
      <circle cx="7" cy="7" r="1.7" fill={hole} />
    </svg>
  );
}

// ================================================================
// TICKET 3D
// ================================================================

const CUT = 196; // hauteur de la perforation

function OffreTicket({
  offre, onEdit, onDelete, onView, canManage,
}: {
  offre: Offre;
  onEdit: (o: Offre) => void;
  onDelete: (o: Offre) => void;
  onView: (o: Offre) => void;
  canManage: boolean;
}) {
  const [tilt, setTilt] = useState({ x: 0, y: 0, on: false });
  const inv = offre.est_populaire; // ticket noir pour l'offre populaire
  const fg = inv ? "#ffffff" : "#0a0a0a";
  const mute = inv ? "#9a9a95" : "#71717A";
  const line = inv ? "#2e2e2e" : "#E7E7E4";

  const mask = `radial-gradient(circle 11px at 0 ${CUT}px,#0000 98%,#000), radial-gradient(circle 11px at 100% ${CUT}px,#0000 98%,#000)`;

  return (
    <div style={{ perspective: 900 }} className="flex justify-center">
      <div
        onMouseMove={e => {
          const r = e.currentTarget.getBoundingClientRect();
          setTilt({ x: (e.clientX - r.left) / r.width - 0.5, y: (e.clientY - r.top) / r.height - 0.5, on: true });
        }}
        onMouseLeave={() => setTilt({ x: 0, y: 0, on: false })}
        className="w-full max-w-[300px]"
        style={{
          transformStyle: "preserve-3d",
          transform: `rotateX(${-tilt.y * 10}deg) rotateY(${tilt.x * 12}deg) translateY(${tilt.on ? -4 : 0}px)`,
          transition: tilt.on ? "transform .08s linear" : "transform .45s cubic-bezier(.2,.8,.2,1)",
          filter: `drop-shadow(0 ${tilt.on ? 22 : 12}px ${tilt.on ? 22 : 14}px rgba(0,0,0,${tilt.on ? 0.22 : 0.12}))`,
        }}
      >
        <div
          className="relative"
          style={{
            background: inv ? INK : "#fff",
            color: fg,
            borderRadius: 10,
            WebkitMask: mask,
            mask,
            WebkitMaskComposite: "source-in",
            maskComposite: "intersect",
            opacity: offre.statut === "INACTIF" ? 0.55 : 1,
          } as React.CSSProperties}
        >
          {/* Haut : tag 3D */}
          <div
            className="relative flex items-center justify-center"
            style={{
              height: CUT,
              transformStyle: "preserve-3d",
              backgroundImage: `repeating-linear-gradient(135deg, transparent 0 9px, ${inv ? "rgba(255,255,255,0.05)" : "rgba(0,0,0,0.035)"} 9px 10px)`,
              borderRadius: "10px 10px 0 0",
            }}
          >
            <div className="absolute top-3.5 left-4 right-4 flex items-center justify-between text-[10px] font-semibold tracking-[1.2px] uppercase" style={{ color: mute }}>
              <span>{DUREES[offre.duree] || offre.duree}</span>
              <span className="flex items-center gap-1.5">
                {offre.est_populaire && <><Ico d={I.star} s={10} /> Populaire</>}
                {!offre.est_populaire && offre.est_meilleur_rapport && "Meilleur rapport"}
              </span>
            </div>
            <div style={{ transform: `translateX(${tilt.x * 10}px) translateY(${tilt.y * 8}px) rotate(${-8 + tilt.x * 6}deg)`, transition: "transform .12s" }}>
              <Tag3D inv={inv} />
            </div>
            {offre.icon && (
              <span className="absolute bottom-3 left-4 text-xl">{offre.icon}</span>
            )}
          </div>

          {/* Perforation */}
          <div className="absolute left-5 right-5" style={{ top: CUT, borderTop: `1.5px dashed ${line}` }} />

          {/* Bas : infos */}
          <div className="px-4 pt-5 pb-3.5">
            <div className="flex items-start justify-between gap-2">
              <div className="min-w-0">
                <h3 className="text-[15px] font-semibold tracking-[-0.2px] truncate">{offre.nom}</h3>
                <span className="text-[10.5px] font-mono tracking-wide" style={{ color: mute }}>{offre.code}</span>
              </div>
              <span
                className="inline-flex items-center gap-1.5 rounded-md px-2 py-0.5 text-[10px] font-medium flex-shrink-0"
                style={{ border: `1px solid ${line}` }}
              >
                <span className="w-1.5 h-1.5 rounded-full" style={{ background: offre.statut === "ACTIF" ? fg : "transparent", border: `1px solid ${fg}` }} />
                {offre.statut === "ACTIF" ? "Actif" : "Inactif"}
              </span>
            </div>

            <div className="flex items-end justify-between mt-3">
              <div>
                <div className="text-[24px] font-semibold tracking-[-1px] leading-none">
                  {offre.prix.toLocaleString()} <span className="text-[11px] font-medium" style={{ color: mute }}>{offre.devise}</span>
                </div>
                {offre.prix_original && offre.prix_original > offre.prix && (
                  <div className="text-[10.5px] line-through mt-1" style={{ color: mute }}>
                    {offre.prix_original.toLocaleString()} {offre.devise}
                  </div>
                )}
              </div>
              {offre.essai_gratuit && (
                <span className="rounded-md px-1.5 py-0.5 text-[10px] font-medium" style={{ background: inv ? "#1f1f1f" : "#f3f3ee" }}>
                  Essai {offre.duree_essai_jours}j
                </span>
              )}
            </div>

            <div className="grid grid-cols-2 gap-2 mt-3">
              {[
                { i: I.users, v: String(offre.nombre_abonnes), l: "Abonnés" },
                { i: I.dollar, v: offre.total_revenu.toLocaleString(), l: "Revenu" },
              ].map(m => (
                <div key={m.l} className="rounded-md px-2.5 py-2" style={{ border: `1px solid ${line}`, background: inv ? "#141414" : "#fafaf7" }}>
                  <div className="text-[9px] uppercase tracking-[1px]" style={{ color: mute }}>{m.l}</div>
                  <div className="flex items-center gap-1 text-[12px] font-semibold mt-0.5"><Ico d={m.i} s={12} /> {m.v}</div>
                </div>
              ))}
            </div>

            <div className="flex gap-1.5 mt-3">
              {[
                { i: I.eye, l: "Détails", f: () => onView(offre), show: true },
                { i: I.edit, l: "Modifier", f: () => onEdit(offre), show: canManage },
                { i: I.trash, l: "Supprimer", f: () => onDelete(offre), show: canManage },
              ].filter(b => b.show).map(b => (
                <button
                  key={b.l}
                  title={b.l}
                  onClick={b.f}
                  className="flex-1 h-[30px] inline-flex items-center justify-center rounded-md cursor-pointer transition-all duration-150"
                  style={{ border: `1px solid ${line}`, color: fg, background: "transparent" }}
                  onMouseEnter={e => { e.currentTarget.style.background = fg; e.currentTarget.style.color = inv ? INK : "#fff"; }}
                  onMouseLeave={e => { e.currentTarget.style.background = "transparent"; e.currentTarget.style.color = fg; }}
                >
                  <Ico d={b.i} s={13} />
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

// ================================================================
// COMPOSANT PRINCIPAL
// ================================================================

export default function Offres({ onNotify, role }: { onNotify?: (message: string, type: string) => void; role: 'superadmin' | 'admin' | 'receptionniste' }) {
  const notify = onNotify || ((message: string, type: string) => console.log(message, type));
  const canManage = role === 'superadmin';

  // États
  const [offres, setOffres] = useState<Offre[]>([]);
  const [loading, setLoading] = useState<boolean>(true);
  const [search, setSearch] = useState<string>("");
  const [filterStatus, setFilterStatus] = useState<string>("all");
  const [modal, setModal] = useState<string | null>(null);
  const [editingOffre, setEditingOffre] = useState<Offre | null>(null);
  const [viewingOffre, setViewingOffre] = useState<Offre | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const emptyForm: CreateOffreRequest = {
    code: "",
    nom: "",
    description: "",
    duree: "MENSUEL",
    prix: 0,
    devise: "XOF",
    prix_original: undefined,
    reduction_pourcentage: undefined,
    fonctionnalites: {},
    renouvellement_automatique: true,
    grace_period_jours: 7,
    icon: "",
    couleur: "#0a0a0a",
    ordre_affichage: 0,
    est_populaire: false,
    est_meilleur_rapport: false,
  };
  const [form, setForm] = useState<CreateOffreRequest>(emptyForm);

  // Charger les offres
  const loadOffres = async () => {
    try {
      setLoading(true);
      const result = await invoke<{ success: boolean; data: Offre[] }>('get_all_offres', { actifSeulement: false });
      if (result.success) {
        setOffres(result.data);
      }
    } catch (error) {
      console.error('❌ Erreur de chargement:', error);
      showToast('❌ Erreur de chargement des offres', 'red');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadOffres();
  }, []);

  function showToast(msg: string, type: Toast["type"] = "green"): void {
    setToast({ msg, type });
    setTimeout(() => setToast(null), 3000);
    notify(msg, type);
  }

  // Créer une offre
  const handleCreate = async () => {
    try {
      if (!form.nom || !form.code) {
        showToast('❌ Veuillez remplir le nom et le code', 'red');
        return;
      }

      showToast('Création de l\'offre...', 'blue');

      const result = await invoke<{ success: boolean; data: Offre }>('create_offre', { request: form });

      if (result.success) {
        showToast(`✅ Offre "${result.data.nom}" créée avec succès`, 'green');
        setModal(null);
        await loadOffres();
        resetForm();
      }
    } catch (error) {
      console.error('❌ Erreur de création:', error);
      showToast(`❌ Erreur: ${error}`, 'red');
    }
  };

  // Mettre à jour une offre
  const handleUpdate = async () => {
    try {
      if (!editingOffre) return;

      showToast('Mise à jour de l\'offre...', 'blue');

      const updateData: UpdateOffreRequest = {
        nom: form.nom,
        description: form.description,
        statut: editingOffre.statut,
        prix: form.prix,
        prix_original: form.prix_original,
        reduction_pourcentage: form.reduction_pourcentage,
        fonctionnalites: form.fonctionnalites,
        renouvellement_automatique: form.renouvellement_automatique,
        grace_period_jours: form.grace_period_jours,
        icon: form.icon,
        couleur: form.couleur,
        ordre_affichage: form.ordre_affichage,
        est_populaire: form.est_populaire,
        est_meilleur_rapport: form.est_meilleur_rapport,
      };

      const result = await invoke<{ success: boolean; data: Offre }>('update_offre', {
        offreId: editingOffre.offre_id,
        request: updateData
      });

      if (result.success) {
        showToast(`✅ Offre "${result.data.nom}" mise à jour`, 'green');
        setModal(null);
        setEditingOffre(null);
        await loadOffres();
        resetForm();
      }
    } catch (error) {
      console.error('❌ Erreur de mise à jour:', error);
      showToast(`❌ Erreur: ${error}`, 'red');
    }
  };

  // Supprimer une offre
  const handleDelete = async (offre: Offre) => {
    if (!confirm(`Supprimer l'offre "${offre.nom}" ?`)) return;

    try {
      showToast('Suppression en cours...', 'amber');

      const result = await invoke<{ success: boolean }>('delete_offre', { offreId: offre.offre_id });

      if (result.success) {
        showToast(`✅ Offre "${offre.nom}" supprimée`, 'green');
        await loadOffres();
      }
    } catch (error) {
      console.error('❌ Erreur de suppression:', error);
      showToast(`❌ Erreur: ${error}`, 'red');
    }
  };

  const resetForm = () => setForm(emptyForm);

  // Ouvrir le modal d'édition
  const openEditModal = (offre: Offre) => {
    setEditingOffre(offre);
    setForm({
      code: offre.code,
      nom: offre.nom,
      description: offre.description || "",
      duree: offre.duree,
      prix: offre.prix,
      devise: offre.devise,
      prix_original: offre.prix_original,
      reduction_pourcentage: offre.reduction_pourcentage,
      fonctionnalites: offre.fonctionnalites || {},
      renouvellement_automatique: offre.renouvellement_automatique,
      grace_period_jours: offre.grace_period_jours,
      icon: offre.icon || "",
      couleur: offre.couleur || "#0a0a0a",
      ordre_affichage: offre.ordre_affichage,
      est_populaire: offre.est_populaire,
      est_meilleur_rapport: offre.est_meilleur_rapport,
    });
    setModal("edit");
  };

  // Filtrer les offres
  const filteredOffres = offres.filter(o => {
    const matchesSearch = o.nom.toLowerCase().includes(search.toLowerCase()) ||
                          o.code.toLowerCase().includes(search.toLowerCase());
    const matchesStatus = filterStatus === "all" || o.statut === filterStatus;
    return matchesSearch && matchesStatus;
  });

  const stats = {
    total: offres.length,
    actif: offres.filter(o => o.statut === "ACTIF").length,
    inactif: offres.filter(o => o.statut === "INACTIF").length,
    revenuTotal: offres.reduce((sum, o) => sum + o.total_revenu, 0),
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center py-12">
        <div className="flex flex-col items-center gap-4">
          <div className="w-8 h-8 border-2 border-[#0a0a0a] border-t-transparent rounded-full animate-spin" />
          <p className="text-[#71717A]">Chargement des offres...</p>
        </div>
      </div>
    );
  }

  const Field = ({ label, children }: { label: string; children: React.ReactNode }) => (
    <div><div className={labelCls}>{label}</div>{children}</div>
  );

  const Check = ({ label, k }: { label: string; k: "renouvellement_automatique" | "est_populaire" | "est_meilleur_rapport" }) => (
    <label className="flex items-center gap-2 text-[12px] text-[#0a0a0a] cursor-pointer">
      <input type="checkbox" checked={!!form[k]} onChange={e => setForm({ ...form, [k]: e.target.checked })} className="accent-[#0a0a0a] w-3.5 h-3.5" />
      {label}
    </label>
  );

  const Modal = ({ title, onClose, children, footer, max = 600 }: { title: string; onClose: () => void; children: React.ReactNode; footer: React.ReactNode; max?: number }) => (
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-[1000] p-5 animate-fade-in" onClick={e => e.target === e.currentTarget && onClose()}>
      <div className="bg-[#f3f3ee] rounded-lg w-full max-h-[90vh] overflow-y-auto animate-slide-up shadow-[0_30px_60px_rgba(0,0,0,0.3)]" style={{ maxWidth: max }}>
        <div className="p-5 pb-4 flex items-center justify-between sticky top-0 bg-[#f3f3ee] z-10 rounded-t-3xl">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-md bg-[#0a0a0a] text-white flex items-center justify-center"><Ico d={I.tag} s={14} /></div>
            <span className="text-sm font-semibold">{title}</span>
          </div>
          <button className="w-7 h-7 rounded-md bg-white border border-[#E7E7E4] text-[#0a0a0a] cursor-pointer flex items-center justify-center hover:border-[#CFCFCA]" onClick={onClose}>
            <Ico d={I.close} s={13} />
          </button>
        </div>
        <div className="px-5 pb-5">{children}</div>
        <div className="p-4 pt-3 flex justify-end gap-2 sticky bottom-0 bg-[#f3f3ee] rounded-b-3xl">{footer}</div>
      </div>
    </div>
  );

  return (
    <div className="font-['DM_Sans','IBM_Plex_Sans',sans-serif] text-[13px] text-[#0a0a0a] antialiased">
      <style>{`
        @keyframes slideUp { from{opacity:0;transform:translateY(16px)} to{opacity:1;transform:translateY(0)} }
        @keyframes fadeIn { from{opacity:0} to{opacity:1} }
        .animate-slide-up { animation: slideUp .25s cubic-bezier(0.4,0,0.2,1) both; }
        .animate-fade-in { animation: fadeIn .2s ease both; }
      `}</style>

      {/* TOPBAR */}
      <div className="flex items-end justify-between mb-6 animate-slide-up">
        <div>
          <div className="text-[28px] font-semibold tracking-[-0.8px] leading-tight">Offres</div>
          <div className="text-xs text-[#71717A] mt-1">{offres.length} offres · {stats.actif} actives</div>
        </div>
        {canManage && (
          <button className={btnDark} onClick={() => { resetForm(); setModal("create"); }}>
            <Ico d={I.plus} s={13} /> Nouvelle offre
          </button>
        )}
      </div>

      {/* STATS */}
      <div className="grid grid-cols-4 gap-3 mb-5 max-[900px]:grid-cols-2 max-[640px]:grid-cols-1">
        {[
          { l: "Total", v: stats.total },
          { l: "Actives", v: stats.actif },
          { l: "Inactives", v: stats.inactif },
          { l: "Revenu total", v: `${stats.revenuTotal.toLocaleString()} FCFA` },
        ].map(s => (
          <div key={s.l} className="bg-white rounded-md border border-[#E7E7E4] p-4 px-5">
            <div className="text-[11px] text-[#71717A] mb-1">{s.l}</div>
            <div className="text-[26px] font-semibold tracking-[-1px]">{s.v}</div>
          </div>
        ))}
      </div>

      {/* FILTRES */}
      <div className="flex gap-2 mb-6 items-center flex-wrap">
        <div className="flex items-center gap-2 bg-white border border-[#E7E7E4] rounded-md px-3.5 h-[38px] flex-1 max-w-[380px] transition-colors focus-within:border-[#0a0a0a] text-[#71717A]">
          <Ico d={I.search} s={13} />
          <input
            placeholder="Rechercher une offre..."
            value={search}
            onChange={e => setSearch(e.target.value)}
            className="bg-transparent border-none outline-none text-[#0a0a0a] text-[13px] flex-1 placeholder:text-[#A1A1AA]"
          />
        </div>
        {[["all", "Toutes"], ["ACTIF", "Actives"], ["INACTIF", "Inactives"]].map(([v, l]) => (
          <button
            key={v}
            onClick={() => setFilterStatus(v)}
            className={`h-[38px] px-4 rounded-md text-xs font-medium cursor-pointer transition-all border ${filterStatus === v ? "bg-[#0a0a0a] text-white border-[#0a0a0a]" : "bg-white text-[#0a0a0a] border-[#E7E7E4] hover:border-[#CFCFCA]"}`}
          >
            {l}
          </button>
        ))}
        <div className="flex-1" />
        <span className="text-[11px] text-[#71717A]">{filteredOffres.length} résultat{filteredOffres.length !== 1 ? "s" : ""}</span>
      </div>

      {/* GRILLE DE TICKETS */}
      {filteredOffres.length === 0 ? (
        <div className="py-14 text-center text-[#71717A] bg-white rounded-lg border border-[#E7E7E4]">
          <div className="flex justify-center"><Ico d={I.tag} s={32} /></div>
          <div className="text-sm mt-3 text-[#0a0a0a]">Aucune offre trouvée</div>
          <div className="text-xs mt-1">Créez une nouvelle offre pour commencer</div>
        </div>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-x-6 gap-y-9 px-1 pb-6">
          {filteredOffres.map(offre => (
            <OffreTicket
              key={offre.offre_id}
              offre={offre}
              onEdit={openEditModal}
              onDelete={handleDelete}
              onView={(o) => { setViewingOffre(o); setModal("view"); }}
              canManage={canManage}
            />
          ))}
        </div>
      )}

      {/* MODAL CRÉER / ÉDITER */}
      {(modal === "create" || modal === "edit") && (
        <Modal
          title={modal === "create" ? "Créer une offre" : `Modifier ${editingOffre?.nom}`}
          onClose={() => setModal(null)}
          footer={
            <>
              <button className={btnGhost} onClick={() => setModal(null)}>Annuler</button>
              <button className={btnDark} onClick={modal === "create" ? handleCreate : handleUpdate}>
                <Ico d={I.check} s={13} /> {modal === "create" ? "Créer" : "Mettre à jour"}
              </button>
            </>
          }
        >
          <div className="grid grid-cols-2 gap-3 mb-3.5">
            <Field label="Code">
              <input className={inputCls + " font-mono"} placeholder="EX: BASIC_MENSUEL" value={form.code} onChange={e => setForm({ ...form, code: e.target.value.toUpperCase() })} />
            </Field>
            <Field label="Nom">
              <input className={inputCls} placeholder="Nom de l'offre" value={form.nom} onChange={e => setForm({ ...form, nom: e.target.value })} />
            </Field>
          </div>

          <div className="mb-3.5">
            <Field label="Description">
              <textarea className={inputCls + " resize-y min-h-[56px]"} rows={2} placeholder="Description de l'offre..." value={form.description || ""} onChange={e => setForm({ ...form, description: e.target.value })} />
            </Field>
          </div>

          <div className="grid grid-cols-2 gap-3 mb-3.5">
            <Field label="Prix">
              <input className={inputCls} type="number" value={form.prix} onChange={e => setForm({ ...form, prix: parseInt(e.target.value) || 0 })} />
            </Field>
            <Field label="Devise">
              <select className={inputCls + " cursor-pointer appearance-none"} value={form.devise} onChange={e => setForm({ ...form, devise: e.target.value })}>
                <option value="XOF">FCFA (XOF)</option>
                <option value="EUR">Euro (€)</option>
                <option value="USD">Dollar ($)</option>
              </select>
            </Field>
          </div>

          <div className="mb-3.5">
            <Field label="Durée">
              <select className={inputCls + " cursor-pointer appearance-none"} value={form.duree} onChange={e => setForm({ ...form, duree: e.target.value as any })}>
                {Object.entries(DUREES).map(([v, l]) => <option key={v} value={v}>{l}</option>)}
              </select>
            </Field>
          </div>

          <div className="grid grid-cols-2 gap-3 mb-3.5">
            <Field label="Période de grâce (jours)">
              <input className={inputCls} type="number" value={form.grace_period_jours} onChange={e => setForm({ ...form, grace_period_jours: parseInt(e.target.value) || 7 })} />
            </Field>
            <Field label="Ordre d'affichage">
              <input className={inputCls} type="number" value={form.ordre_affichage} onChange={e => setForm({ ...form, ordre_affichage: parseInt(e.target.value) || 0 })} />
            </Field>
          </div>

          <div className="grid grid-cols-2 gap-2 mb-3.5">
            <Check label="Renouvellement automatique" k="renouvellement_automatique" />
            <Check label="Populaire (ticket noir)" k="est_populaire" />
            <Check label="Meilleur rapport" k="est_meilleur_rapport" />
          </div>

          <Field label="Icône (emoji)">
            <input className={inputCls + " text-[20px]"} placeholder="📦" value={form.icon || ""} onChange={e => setForm({ ...form, icon: e.target.value })} />
          </Field>
        </Modal>
      )}

      {/* MODAL DÉTAILS */}
      {modal === "view" && viewingOffre && (
        <Modal
          title={`${viewingOffre.icon || ""} ${viewingOffre.nom}`}
          max={540}
          onClose={() => setModal(null)}
          footer={<button className={btnGhost} onClick={() => setModal(null)}>Fermer</button>}
        >
          <div className="grid grid-cols-2 gap-2.5">
            {[
              { l: "Code", v: viewingOffre.code, mono: true },
              { l: "Statut", v: viewingOffre.statut === "ACTIF" ? "● Actif" : "○ Inactif" },
              { l: "Prix", v: `${viewingOffre.prix.toLocaleString()} ${viewingOffre.devise}` },
              { l: "Durée", v: DUREES[viewingOffre.duree] || viewingOffre.duree },
              { l: "Abonnés", v: String(viewingOffre.nombre_abonnes) },
              { l: "Revenu total", v: `${viewingOffre.total_revenu.toLocaleString()} ${viewingOffre.devise}` },
              { l: "Période de grâce", v: `${viewingOffre.grace_period_jours} jours` },
              { l: "Ordre d'affichage", v: String(viewingOffre.ordre_affichage) },
            ].map(c => (
              <div key={c.l} className="bg-white rounded-md p-3 border border-[#E7E7E4]">
                <div className={labelCls + " !mb-0.5"}>{c.l}</div>
                <div className={`text-[13px] font-medium ${c.mono ? "font-mono" : ""}`}>{c.v}</div>
              </div>
            ))}
            {viewingOffre.description && (
              <div className="col-span-2 bg-white rounded-md p-3 border border-[#E7E7E4]">
                <div className={labelCls + " !mb-0.5"}>Description</div>
                <div className="text-[13px] text-[#52525B]">{viewingOffre.description}</div>
              </div>
            )}
            <div className="col-span-2 bg-white rounded-md p-3 border border-[#E7E7E4]">
              <div className={labelCls + " !mb-0.5"}>Fonctionnalités</div>
              <div className="text-xs text-[#52525B] font-mono whitespace-pre-wrap">
                {viewingOffre.fonctionnalites ? JSON.stringify(viewingOffre.fonctionnalites, null, 2) : "Aucune"}
              </div>
            </div>
          </div>
        </Modal>
      )}

      {/* TOAST */}
      {toast && (
        <div className="fixed bottom-6 right-6 bg-[#0a0a0a] text-white rounded-md py-2.5 px-4 flex items-center gap-2.5 z-[9999] text-xs min-w-[260px] animate-slide-up shadow-[0_12px_30px_rgba(0,0,0,0.3)]">
          <div className="w-1.5 h-1.5 rounded-full bg-white flex-shrink-0" />
          {toast.msg}
        </div>
      )}
    </div>
  );
}