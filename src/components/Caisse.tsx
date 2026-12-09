// frontend/src/components/Caisse.tsx
//
// Module de caisse — historique simple des entrées (paiements reçus à
// l'agence) et sorties (dépenses). Les entrées liées à la réactivation d'un
// abonnement se font depuis la page Abonnements (bouton "Encaisser &
// réactiver") ; ce module permet en plus les entrées libres (acomptes,
// régularisations) et les sorties.
import { useState, useEffect } from 'react';
import type { ElementType, ReactNode } from 'react';
import {
  FiDollarSign, FiArrowDownCircle, FiArrowUpCircle, FiRefreshCw, FiPlus,
  FiX, FiInfo, FiCheckCircle, FiAlertCircle,
} from 'react-icons/fi';
import { invoke } from '@tauri-apps/api/core';

interface Mouvement {
  mouvement_id: string;
  type_mouvement: 'ENTREE' | 'SORTIE';
  montant: number;
  devise: string;
  moyen_paiement?: string | null;
  motif?: string | null;
  id_etablissement?: string | null;
  abonnement_id?: string | null;
  reactivation_demandee: boolean;
  reactivation_statut: 'NON_APPLICABLE' | 'REUSSIE' | 'ECHOUEE';
  reactivation_erreur?: string | null;
  description?: string | null;
  created_at: string;
}

interface CaisseStats {
  total_entrees: number;
  total_sorties: number;
  solde: number;
}

interface CaisseProps {
  onNotify: (message: string, type: 'green' | 'red' | 'amber' | 'blue') => void;
}

const MOYENS: Record<string, string> = {
  ESPECES: 'Espèces',
  MTN_MONEY: 'MTN Money',
  AIRTELL_MONEY: 'Airtel Money',
  ORANGE_MONEY: 'Orange Money',
  CARTE: 'Carte',
  WAVE: 'Wave',
};

function formatMontant(montant: number): string {
  return `${montant.toLocaleString('fr-FR')} XOF`;
}

function formatDate(dateStr: string): string {
  const date = new Date(dateStr);
  return date.toLocaleString('fr-FR', { day: '2-digit', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });
}

/* ───────────── Éléments communs ───────────── */

const card = 'min-w-0 rounded-2xl border border-[#E7E7E4] bg-white';
const btnBase =
  'inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] px-3.5 text-[13px] font-medium transition-all duration-200 disabled:cursor-not-allowed disabled:opacity-50';
const inputCls =
  'h-11 w-full rounded-[10px] border border-[#E7E7E4] bg-white px-3.5 text-[14px] text-[#111] outline-none transition-all duration-200 placeholder:text-[#A1A1AA] focus:border-[#111] focus:shadow-[0_0_0_4px_rgba(17,17,17,0.06)]';

function IconBox({ icon: Icon, size = 14, dark = false }: { icon: ElementType; size?: number; dark?: boolean }) {
  return (
    <span
      className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border ${
        dark ? 'border-[#111] bg-[#111] text-white' : 'border-[#E7E7E4] bg-white text-[#52525B]'
      }`}
    >
      <Icon size={size} />
    </span>
  );
}

function StatCard({ label, value, icon: Icon, emphasis = false }: { label: string; value: string; icon: ElementType; emphasis?: boolean }) {
  return (
    <div className={`${card} p-5 transition-colors duration-300 ${emphasis ? 'border-[#111] bg-[#111]' : 'hover:border-[#CFCFCA]'}`}>
      <div className="mb-6 flex items-center justify-between">
        <span className={`text-[13px] font-medium ${emphasis ? 'text-white/60' : 'text-[#71717A]'}`}>{label}</span>
        {emphasis ? (
          <span className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/20 bg-white/10 text-white">
            <Icon size={14} />
          </span>
        ) : (
          <IconBox icon={Icon} />
        )}
      </div>
      <span
        className={`block truncate text-[28px] font-semibold leading-none tracking-[-0.035em] tabular-nums ${
          emphasis ? 'text-white' : 'text-[#111]'
        }`}
      >
        {value}
      </span>
    </div>
  );
}

function Modal({ title, intro, onClose, children, footer }: {
  title: string;
  intro?: string;
  onClose: () => void;
  children: ReactNode;
  footer: ReactNode;
}) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[2px] animate-[cqFade_0.2s_ease]"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={title}
        className="w-full max-w-[440px] rounded-2xl border border-[#E7E7E4] bg-white p-6 shadow-[0_24px_60px_-20px_rgba(0,0,0,0.35)] animate-[cqPop_0.3s_cubic-bezier(0.22,1,0.36,1)]"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-5 flex items-start justify-between gap-3">
          <div>
            <h3 className="text-[17px] font-semibold tracking-[-0.02em] text-[#111]">{title}</h3>
            {intro && <p className="mt-1.5 text-[13px] leading-relaxed text-[#71717A]">{intro}</p>}
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Fermer"
            className="flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-lg border border-[#E7E7E4] bg-white text-[#71717A] transition-colors hover:border-[#CFCFCA] hover:text-[#111]"
          >
            <FiX size={15} />
          </button>
        </div>
        <div className="flex flex-col gap-4">{children}</div>
        <div className="mt-6 flex justify-end gap-2">{footer}</div>
      </div>
    </div>
  );
}

function Field({ label, htmlFor, children }: { label: string; htmlFor: string; children: ReactNode }) {
  return (
    <div>
      <label htmlFor={htmlFor} className="mb-2 block text-[13px] font-medium text-[#111]">{label}</label>
      {children}
    </div>
  );
}

function AmountInput({ id, value, onChange }: { id: string; value: number; onChange: (n: number) => void }) {
  return (
    <div className="relative">
      <input
        id={id}
        type="number"
        inputMode="numeric"
        min={0}
        autoFocus
        placeholder="0"
        value={value || ''}
        onChange={(e) => onChange(parseInt(e.target.value) || 0)}
        className={`${inputCls} pr-14 tabular-nums`}
      />
      <span className="pointer-events-none absolute right-3.5 top-1/2 -translate-y-1/2 text-[12px] font-medium text-[#A1A1AA]">XOF</span>
    </div>
  );
}

const btnGhost = `${btnBase} border border-[#E7E7E4] bg-white text-[#111] hover:border-[#CFCFCA]`;
const btnSolid = `${btnBase} border border-[#111] bg-[#111] text-white hover:bg-[#2A2A2A]`;

/* ───────────── Modales ───────────── */

function SortieModal({ onClose, onSuccess, onNotify }: {
  onClose: () => void;
  onSuccess: () => void;
  onNotify: CaisseProps['onNotify'];
}) {
  const [montant, setMontant] = useState<number>(0);
  const [motif, setMotif] = useState('');
  const [description, setDescription] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async () => {
    if (montant <= 0 || !motif.trim()) {
      onNotify('Montant et motif requis', 'red');
      return;
    }
    setSubmitting(true);
    try {
      const result = await invoke<{ success: boolean; message?: string; error?: string }>('enregistrer_sortie_caisse', {
        request: { montant, motif, description: description || null }
      });
      if (result.success) {
        onNotify(result.message || 'Sortie enregistrée', 'green');
        onSuccess();
        onClose();
      } else {
        onNotify(result.error || "Échec de l'enregistrement", 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <Modal
      title="Nouvelle sortie de caisse"
      onClose={onClose}
      footer={
        <>
          <button className={btnGhost} onClick={onClose} disabled={submitting}>Annuler</button>
          <button className={btnSolid} onClick={handleSubmit} disabled={submitting}>
            {submitting ? 'Enregistrement...' : 'Enregistrer la sortie'}
          </button>
        </>
      }
    >
      <Field label="Montant" htmlFor="cs-montant">
        <AmountInput id="cs-montant" value={montant} onChange={setMontant} />
      </Field>
      <Field label="Motif" htmlFor="cs-motif">
        <input
          id="cs-motif"
          type="text"
          value={motif}
          onChange={(e) => setMotif(e.target.value)}
          placeholder="Ex: Fournitures, transport..."
          className={inputCls}
        />
      </Field>
      <Field label="Note (optionnel)" htmlFor="cs-note">
        <input id="cs-note" type="text" value={description} onChange={(e) => setDescription(e.target.value)} className={inputCls} />
      </Field>
    </Modal>
  );
}

function EntreeLibreModal({ onClose, onSuccess, onNotify }: {
  onClose: () => void;
  onSuccess: () => void;
  onNotify: CaisseProps['onNotify'];
}) {
  const [montant, setMontant] = useState<number>(0);
  const [moyenPaiement, setMoyenPaiement] = useState('ESPECES');
  const [description, setDescription] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async () => {
    if (montant <= 0) {
      onNotify('Montant invalide', 'red');
      return;
    }
    setSubmitting(true);
    try {
      const result = await invoke<{ success: boolean; message?: string; error?: string }>('enregistrer_entree_caisse', {
        request: { montant, moyen_paiement: moyenPaiement, description: description || null }
      });
      if (result.success) {
        onNotify(result.message || 'Entrée enregistrée', 'green');
        onSuccess();
        onClose();
      } else {
        onNotify(result.error || "Échec de l'enregistrement", 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <Modal
      title="Nouvelle entrée libre"
      onClose={onClose}
      footer={
        <>
          <button className={btnGhost} onClick={onClose} disabled={submitting}>Annuler</button>
          <button className={btnSolid} onClick={handleSubmit} disabled={submitting}>
            {submitting ? 'Enregistrement...' : "Enregistrer l'entrée"}
          </button>
        </>
      }
    >
      <div className="flex items-start gap-2.5 rounded-[10px] border border-[#E7E7E4] bg-[#F4F4F5] px-3.5 py-3 text-[12.5px] leading-relaxed text-[#52525B]">
        <FiInfo size={14} className="mt-0.5 shrink-0" />
        <span>
          Pour un paiement d'abonnement (avec réactivation automatique), utilisez plutôt le bouton
          « Encaisser &amp; réactiver » depuis la page Abonnements.
        </span>
      </div>
      <Field label="Montant" htmlFor="ce-montant">
        <AmountInput id="ce-montant" value={montant} onChange={setMontant} />
      </Field>
      <Field label="Moyen de paiement" htmlFor="ce-moyen">
        <select id="ce-moyen" value={moyenPaiement} onChange={(e) => setMoyenPaiement(e.target.value)} className={`${inputCls} cursor-pointer`}>
          {Object.entries(MOYENS).map(([value, label]) => (
            <option key={value} value={value}>{label}</option>
          ))}
        </select>
      </Field>
      <Field label="Note (optionnel)" htmlFor="ce-note">
        <input id="ce-note" type="text" value={description} onChange={(e) => setDescription(e.target.value)} className={inputCls} />
      </Field>
    </Modal>
  );
}

/* ───────────── Page ───────────── */

export default function Caisse({ onNotify }: CaisseProps) {
  const [loading, setLoading] = useState(true);
  const [mouvements, setMouvements] = useState<Mouvement[]>([]);
  const [stats, setStats] = useState<CaisseStats>({ total_entrees: 0, total_sorties: 0, solde: 0 });
  const [showSortie, setShowSortie] = useState(false);
  const [showEntree, setShowEntree] = useState(false);

  const loadData = async () => {
    setLoading(true);
    try {
      const result = await invoke<{ success: boolean; data: Mouvement[]; stats: CaisseStats }>('get_mouvements_caisse');
      if (result.success) {
        setMouvements(result.data);
        setStats(result.stats);
      }
    } catch (error) {
      onNotify(`Erreur lors du chargement de la caisse: ${error}`, 'red');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadData();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="w-full min-w-0 text-[#111] animate-[cqEnter_0.4s_ease]">
      {/* En-tête */}
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[30px] font-semibold leading-none tracking-[-0.035em]">Caisse</h2>
          <p className="mt-2.5 text-[13px] text-[#71717A]">
            {mouvements.length} mouvement{mouvements.length > 1 ? 's' : ''}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button className={btnGhost} onClick={loadData}>
            <FiRefreshCw size={14} className={loading ? 'animate-spin' : ''} /> Actualiser
          </button>
          <button className={btnGhost} onClick={() => setShowSortie(true)}>
            <FiPlus size={14} /> Sortie
          </button>
          <button className={btnSolid} onClick={() => setShowEntree(true)}>
            <FiPlus size={14} /> Entrée libre
          </button>
        </div>
      </div>

      {/* Totaux */}
      <div className="mb-4 grid grid-cols-[repeat(auto-fit,minmax(230px,1fr))] gap-4">
        <StatCard label="Total entrées" value={formatMontant(stats.total_entrees)} icon={FiArrowDownCircle} />
        <StatCard label="Total sorties" value={formatMontant(stats.total_sorties)} icon={FiArrowUpCircle} />
        <StatCard label="Solde" value={formatMontant(stats.solde)} icon={FiDollarSign} emphasis />
      </div>

      {/* Historique */}
      <div className={`${card} overflow-hidden`}>
        <div className="overflow-x-auto">
          <table className="w-full min-w-[780px] text-[13px]">
            <thead>
              <tr className="text-left text-[12px] font-medium text-[#71717A]">
                <th className="px-5 py-3.5 font-medium">Date</th>
                <th className="px-3 py-3.5 font-medium">Type</th>
                <th className="px-3 py-3.5 text-right font-medium">Montant</th>
                <th className="px-3 py-3.5 font-medium">Moyen / Motif</th>
                <th className="px-3 py-3.5 font-medium">Réactivation</th>
                <th className="px-5 py-3.5 font-medium">Note</th>
              </tr>
            </thead>
            <tbody>
              {mouvements.map((m) => {
                const entree = m.type_mouvement === 'ENTREE';
                return (
                  <tr key={m.mouvement_id} className="border-t border-[#E7E7E4] transition-colors hover:bg-[#FAFAF9]">
                    <td className="whitespace-nowrap px-5 py-3.5 text-[#71717A]">{formatDate(m.created_at)}</td>
                    <td className="px-3 py-3.5">
                      <span
                        className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-medium ${
                          entree ? 'border-[#E7E7E4] bg-[#F4F4F5] text-[#111]' : 'border-[#D4D4D8] bg-white text-[#111]'
                        }`}
                      >
                        {entree ? <FiArrowDownCircle size={11} /> : <FiArrowUpCircle size={11} />}
                        {entree ? 'Entrée' : 'Sortie'}
                      </span>
                    </td>
                    <td className="whitespace-nowrap px-3 py-3.5 text-right font-semibold tabular-nums text-[#111]">
                      <span className={entree ? '' : 'text-[#52525B]'}>{entree ? '+' : '−'} {formatMontant(m.montant)}</span>
                    </td>
                    <td className="px-3 py-3.5 text-[#52525B]">{(m.moyen_paiement && (MOYENS[m.moyen_paiement] || m.moyen_paiement)) || m.motif || '—'}</td>
                    <td className="px-3 py-3.5">
                      {m.reactivation_demandee ? (
                        m.reactivation_statut === 'REUSSIE' ? (
                          <span className="inline-flex items-center gap-1.5 rounded-full border border-[#D4D4D8] bg-white px-2.5 py-1 text-[11px] font-medium text-[#111]">
                            <FiCheckCircle size={11} /> Réussie
                          </span>
                        ) : (
                          <span
                            title={m.reactivation_erreur || undefined}
                            className="inline-flex items-center gap-1.5 rounded-full border border-[#111] bg-[#111] px-2.5 py-1 text-[11px] font-medium text-white"
                          >
                            <FiAlertCircle size={11} /> Échouée
                          </span>
                        )
                      ) : (
                        <span className="text-[#A1A1AA]">—</span>
                      )}
                    </td>
                    <td className="px-5 py-3.5 text-[#52525B]">{m.description || '—'}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>

        {loading && mouvements.length === 0 && (
          <div className="border-t border-[#E7E7E4] p-12 text-center text-[13px] text-[#71717A]">Chargement…</div>
        )}

        {mouvements.length === 0 && !loading && (
          <div className="flex flex-col items-center border-t border-[#E7E7E4] px-6 py-14 text-center">
            <span className="mb-4 flex h-12 w-12 items-center justify-center rounded-2xl border border-[#E7E7E4] bg-[#F4F4F5] text-[#71717A]">
              <FiDollarSign size={20} />
            </span>
            <p className="text-[14px] font-semibold text-[#111]">Aucun mouvement de caisse</p>
            <p className="mt-1 text-[13px] text-[#71717A]">Enregistrez une entrée ou une sortie pour démarrer l'historique.</p>
          </div>
        )}
      </div>

      {showSortie && (
        <SortieModal onClose={() => setShowSortie(false)} onSuccess={loadData} onNotify={onNotify} />
      )}
      {showEntree && (
        <EntreeLibreModal onClose={() => setShowEntree(false)} onSuccess={loadData} onNotify={onNotify} />
      )}

      <style>{`
        @keyframes cqEnter { from { opacity: 0; transform: translateY(12px); } to { opacity: 1; transform: translateY(0); } }
        @keyframes cqFade { from { opacity: 0; } to { opacity: 1; } }
        @keyframes cqPop { from { opacity: 0; transform: translateY(10px) scale(0.98); } to { opacity: 1; transform: none; } }
      `}</style>
    </div>
  );
}