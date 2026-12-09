// frontend/src/components/Abonnements.tsx
import { useState, useEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import {
  FiCreditCard, FiPlus, FiRefreshCw, FiDollarSign,
  FiClock, FiXCircle, FiCheckCircle,
  FiAlertCircle, FiCalendar, FiTrendingUp, FiSearch,
  FiMoreVertical, FiSend, FiPauseCircle,
  FiPlayCircle, FiDownload, FiEye, FiEdit2, FiTrash2,
  FiChevronDown, FiCheck, FiX
} from 'react-icons/fi';
import { invoke } from '@tauri-apps/api/core';

// ================================================================
// TYPES (inchangés : ils reflètent le backend)
// ================================================================

interface Abonnement {
  abonnement_id: string;
  id_etablissement: string;
  nom_etablissement: string;  // ✅ Nom déchiffré de l'établissement
  licence_id: string;
  offre_id?: string;
  plan: string;
  duree: 'MENSUEL' | 'TRIMESTRIEL' | 'SEMESTRIEL' | 'ANNUEL' | 'A_VIE';
  montant_original: number;
  montant_remise: number;
  montant_final: number;
  devise: string;
  date_debut: string;
  date_prochain_paiement?: string;
  date_fin?: string;
  date_annulation?: string;
  statut: 'ACTIF' | 'SUSPENDU' | 'EXPIRE' | 'ANNULE' | 'EN_ATTENTE_PAIEMENT';
  renouvellement_auto: boolean;
  metadata?: any;
  synced: number;
  sync_date?: string;
  created_at: string;
  updated_at: string;
}

interface CreateAbonnementRequest {
  id_etablissement: string;
  licence_id: string;
  plan: string;
  duree: string;
  montant_original: number;
  montant_remise: number;
  montant_final: number;
  devise?: string;
  date_debut: string;
  date_prochain_paiement?: string;
  renouvellement_auto?: boolean;
  metadata?: string;
}

interface AbonnementStats {
  total: number;
  actif: number;
  suspendu: number;
  expire: number;
  annule: number;
  plans: Record<string, number>;
}

interface StatCardProps {
  label: string;
  value: string | number;
  unit?: string;
  icon: React.ElementType;
}

interface AbonnementsProps {
  onNotify: (message: string, type: 'green' | 'red' | 'amber' | 'blue') => void;
  /// ✅ Rôle de l'utilisateur connecté — contrôle les actions visibles sur
  /// chaque carte d'abonnement : le superadmin gère tout, l'admin ne fait
  /// que consulter, le/la réceptionniste ne peut qu'encaisser & réactiver.
  role: 'superadmin' | 'admin' | 'receptionniste';
}

interface Offre {
  offre_id: string;
  nom: string;
  statut: 'ACTIF' | 'INACTIF';
  duree: 'MENSUEL' | 'TRIMESTRIEL' | 'SEMESTRIEL' | 'ANNUEL' | 'A_VIE';
  prix: number;
}

// ✅ Ordre des plans (STANDARD < PREMIUM < GOLDEN côté contrat Djedje) —
// sert uniquement à proposer les offres "supérieures" dans le modal de
// montée de gamme ; la validation définitive est faite côté backend.
function rangPlan(nom: string): number {
  const n = nom.trim().toLowerCase();
  if (n.startsWith('standard') || n.startsWith('basic') || n.startsWith('basique')) return 0;
  if (n.startsWith('premium')) return 1;
  if (n.startsWith('golden') || n.startsWith('gold') || n.startsWith('enterprise')) return 2;
  return -1;
}

// ✅ Ordre des durées — permet de proposer aussi les offres du MÊME plan
// avec un engagement plus long (ex: Golden Mensuel -> Golden Trimestriel).
function rangDuree(duree: string): number {
  const ordre = ['MENSUEL', 'TRIMESTRIEL', 'SEMESTRIEL', 'ANNUEL', 'A_VIE'];
  return ordre.indexOf(duree);
}

// ================================================================
// HELPERS
// ================================================================

function formatMontant(montant: number, devise: string = 'XOF'): string {
  return `${montant.toLocaleString()} ${devise}`;
}

function formatDate(dateStr: string): string {
  if (!dateStr) return '—';
  const date = new Date(dateStr);
  return date.toLocaleDateString('fr-FR', { day: '2-digit', month: 'short', year: 'numeric' });
}

function getStatusLabel(status: Abonnement['statut']): string {
  const labels = {
    'ACTIF': 'Actif',
    'SUSPENDU': 'Suspendu',
    'EXPIRE': 'Expiré',
    'ANNULE': 'Annulé',
    'EN_ATTENTE_PAIEMENT': 'En attente'
  };
  return labels[status] || status;
}

function getDureeLabel(duree: Abonnement['duree']): string {
  const labels = {
    'MENSUEL': 'Mensuel',
    'TRIMESTRIEL': 'Trimestriel',
    'SEMESTRIEL': 'Semestriel',
    'ANNUEL': 'Annuel',
    'A_VIE': 'À vie'
  };
  return labels[duree] || duree;
}

// Styles partagés (noir & blanc, identiques aux pages Clés d'activation et Offres)
const btn = "inline-flex h-9 cursor-pointer items-center justify-center gap-2 rounded-[10px] border px-3.5 text-[13px] font-medium transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-40";
const btnLight = `${btn} border-[#E7E7E4] bg-white text-[#111] hover:border-[#CFCFCA]`;
const btnDark = `${btn} border-[#111] bg-[#111] text-white hover:bg-[#2A2A2A]`;
const field = "w-full rounded-[10px] border border-[#E7E7E4] bg-white px-3 py-2 text-[13px] text-[#111] outline-none transition-colors focus:border-[#111]";
const label = "mb-1.5 block text-[11px] font-semibold uppercase tracking-[0.14em] text-[#71717A]";
const iconBtn = "flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg border border-[#E7E7E4] bg-white text-[#52525B] transition-colors hover:border-[#111] hover:text-[#111]";
const smallBtn = "inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-lg border border-[#E7E7E4] bg-white px-2.5 text-[12px] font-medium text-[#52525B] transition-colors hover:border-[#111] hover:bg-[#111] hover:text-white";

// ================================================================
// COMPOSANTS
// ================================================================

function StatusBadge({ status }: { status: Abonnement['statut'] }) {
  const cls: Record<Abonnement['statut'], string> = {
    ACTIF: 'border-[#D4D4D8] bg-white text-[#111]',
    SUSPENDU: 'border-[#111] bg-[#111] text-white',
    EXPIRE: 'border-[#E7E7E4] bg-[#F4F4F5] text-[#71717A]',
    ANNULE: 'border-[#111] bg-white text-[#111]',
    EN_ATTENTE_PAIEMENT: 'border-dashed border-[#A1A1AA] bg-white text-[#52525B]',
  };
  return (
    <span className={`inline-flex shrink-0 items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium ${cls[status] || cls.EXPIRE}`}>
      <span className="h-1.5 w-1.5 rounded-full bg-current" />
      {getStatusLabel(status)}
    </span>
  );
}

function PlanBadge({ plan }: { plan: string }) {
  const rang = rangPlan(plan);
  const cls = rang >= 2
    ? 'border-[#111] bg-[#111] text-white'
    : rang === 1
      ? 'border-[#111] bg-white text-[#111]'
      : 'border-[#E7E7E4] bg-[#F4F4F5] text-[#52525B]';
  return <span className={`inline-flex shrink-0 items-center rounded-md border px-2 py-0.5 text-[11px] font-medium ${cls}`}>{plan}</span>;
}

function DureeBadge({ duree }: { duree: Abonnement['duree'] }) {
  return (
    <span className="inline-flex shrink-0 items-center gap-1 rounded-md border border-[#E7E7E4] bg-white px-2 py-0.5 text-[11px] font-medium text-[#71717A]">
      <FiClock size={11} />
      {getDureeLabel(duree)}
    </span>
  );
}

// ✅ Menu déroulant personnalisé pour les filtres (même composant que la page Clés d'activation)
function SelectBox({ value, onChange, options }: { value: string; onChange: (v: string) => void; options: { value: string; label: string }[] }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: globalThis.MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') setOpen(false); };
    document.addEventListener('mousedown', onDown);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onDown);
      document.removeEventListener('keydown', onKey);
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
        className={`inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border bg-white px-3.5 text-[13px] font-medium text-[#111] transition-colors ${open ? 'border-[#111]' : 'border-[#E7E7E4] hover:border-[#CFCFCA]'}`}
      >
        {current?.label}
        <span className={`text-[#A1A1AA] transition-transform duration-200 ${open ? 'rotate-180' : ''}`}><FiChevronDown size={14} /></span>
      </button>
      {open && (
        <div
          role="listbox"
          className="absolute left-0 top-[calc(100%+6px)] z-50 w-max min-w-full rounded-xl border border-[#E7E7E4] bg-white p-1 shadow-[0_12px_28px_rgba(0,0,0,0.08)] animate-[abFade_0.15s]"
        >
          {options.map(o => (
            <button
              key={o.value}
              type="button"
              role="option"
              aria-selected={o.value === value}
              onClick={() => { onChange(o.value); setOpen(false); }}
              className={`flex w-full cursor-pointer items-center justify-between gap-6 rounded-lg px-3 py-2 text-left text-[13px] transition-colors hover:bg-[#F4F4F5] ${o.value === value ? 'font-semibold text-[#111]' : 'text-[#52525B]'}`}
            >
              {o.label}
              {o.value === value && <FiCheck size={13} strokeWidth={2.5} />}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function StatCard({ label: lbl, value, unit = '', icon: Icon }: StatCardProps) {
  return (
    <div className="rounded-2xl border border-[#E7E7E4] bg-white px-5 py-4 animate-[abUp_0.45s_cubic-bezier(0.22,1,0.36,1)_both]">
      <div className="mb-3 flex items-center justify-between">
        <span className="text-[11px] font-medium text-[#71717A]">{lbl}</span>
        <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-[#E7E7E4] text-[#52525B]"><Icon size={15} /></span>
      </div>
      <div className="flex items-baseline gap-1.5">
        <span className="text-[26px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-[#111]">{typeof value === 'number' ? value.toLocaleString() : value}</span>
        {unit && <span className="text-[12px] text-[#71717A]">{unit}</span>}
      </div>
    </div>
  );
}

function Meta({ icon: Icon, name, value }: { icon: React.ElementType; name: string; value: string }) {
  return (
    <div className="min-w-0 rounded-xl border border-[#E7E7E4] bg-white px-3 py-2">
      <div className="flex items-center gap-1.5 text-[10px] uppercase tracking-[0.1em] text-[#A1A1AA]"><Icon size={11} />{name}</div>
      <div className="mt-0.5 truncate text-[13px] font-medium text-[#111]" title={value}>{value}</div>
    </div>
  );
}

function SubscriptionCard({ subscription, onAction, role, index }: { subscription: Abonnement; onAction: (action: string, id: string) => void; role: 'superadmin' | 'admin' | 'receptionniste'; index: number }) {
  const canManage = role === 'superadmin';
  const canReactivate = role === 'superadmin' || role === 'receptionniste';
  const remise = subscription.montant_remise > 0 && subscription.montant_original > 0
    ? Math.round((subscription.montant_remise / subscription.montant_original) * 100)
    : 0;

  return (
    <div
      className="flex flex-col rounded-2xl border border-[#E7E7E4] bg-white transition-colors duration-200 hover:border-[#111] animate-[abUp_0.45s_cubic-bezier(0.22,1,0.36,1)_both]"
      style={{ animationDelay: `${Math.min(index, 8) * 45}ms` }}
    >
      {/* En-tête */}
      <div className="flex items-start justify-between gap-3 p-4 pb-3">
        <div className="flex min-w-0 gap-3">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[#111] text-[15px] font-semibold text-white">
            {subscription.nom_etablissement?.charAt(0).toUpperCase() || '?'}
          </div>
          <div className="min-w-0">
            <h3 className="mb-1.5 truncate text-[15px] font-semibold tracking-[-0.01em] text-[#111]">
              {subscription.nom_etablissement || 'Établissement inconnu'}
            </h3>
            <div className="flex flex-wrap items-center gap-1.5">
              <PlanBadge plan={subscription.plan} />
              <DureeBadge duree={subscription.duree} />
            </div>
          </div>
        </div>
        <button className={iconBtn} onClick={() => onAction('menu', subscription.abonnement_id)} aria-label="Plus d'actions">
          <FiMoreVertical size={15} />
        </button>
      </div>

      {/* Montant + statut */}
      <div className="flex items-end justify-between gap-3 px-4 pb-3">
        <div>
          <span className="mb-0.5 block text-[10px] uppercase tracking-[0.12em] text-[#A1A1AA]">Montant</span>
          <span className="font-mono text-[19px] font-semibold tracking-[-0.02em] text-[#111]">
            {formatMontant(subscription.montant_final, subscription.devise)}
          </span>
          {remise > 0 && <span className="ml-2 rounded-md border border-[#E7E7E4] bg-[#F4F4F5] px-1.5 py-0.5 text-[11px] font-medium text-[#52525B]">-{remise}%</span>}
        </div>
        <StatusBadge status={subscription.statut} />
      </div>

      {/* Métadonnées : cartes séparées */}
      <div className="grid flex-1 grid-cols-2 gap-2 px-4 pb-4">
        <Meta icon={FiCalendar} name="Début" value={formatDate(subscription.date_debut)} />
        <Meta icon={FiClock} name="Prochaine facture" value={subscription.date_prochain_paiement ? formatDate(subscription.date_prochain_paiement) : '—'} />
        {subscription.date_fin && <Meta icon={FiXCircle} name="Date fin" value={formatDate(subscription.date_fin)} />}
        <Meta icon={FiRefreshCw} name="Renouvellement" value={subscription.renouvellement_auto ? 'Automatique' : 'Manuel'} />
      </div>

      {/* Actions */}
      <div className="flex flex-wrap gap-1.5 border-t border-[#E7E7E4] p-3">
        <button className={smallBtn} onClick={() => onAction('view', subscription.abonnement_id)} title="Voir les détails">
          <FiEye size={13} /> Détails
        </button>

        {canManage && subscription.statut === 'ACTIF' && (
          <>
            <button className={smallBtn} onClick={() => onAction('suspend', subscription.abonnement_id)} title="Suspendre l'abonnement">
              <FiPauseCircle size={13} /> Suspendre
            </button>
            <button className={smallBtn} onClick={() => onAction('cancel', subscription.abonnement_id)} title="Annuler l'abonnement">
              <FiXCircle size={13} /> Annuler
            </button>
          </>
        )}

        {canManage && (subscription.statut === 'ACTIF' || subscription.statut === 'SUSPENDU') && (
          <button className={smallBtn} onClick={() => onAction('upgrade', subscription.abonnement_id)} title="Changer d'offre">
            <FiTrendingUp size={13} /> Changer d'offre
          </button>
        )}

        {canReactivate && (subscription.statut === 'SUSPENDU' || subscription.statut === 'EXPIRE') && (
          <button
            className="inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-lg border border-[#111] bg-[#111] px-2.5 text-[12px] font-medium text-white transition-colors hover:bg-[#2A2A2A]"
            onClick={() => onAction('reactivate', subscription.abonnement_id)}
            title="Enregistrer le paiement et réactiver l'abonnement"
          >
            <FiPlayCircle size={13} /> Encaisser &amp; réactiver
          </button>
        )}

        {canManage && subscription.statut === 'EN_ATTENTE_PAIEMENT' && (
          <button className={smallBtn} onClick={() => onAction('remind', subscription.abonnement_id)} title="Envoyer un rappel">
            <FiSend size={13} /> Relancer
          </button>
        )}

        {canManage && (
          <>
            <div className="flex-1" />
            <button className={`${smallBtn} !px-2`} onClick={() => onAction('edit', subscription.abonnement_id)} title="Modifier" aria-label="Modifier">
              <FiEdit2 size={13} />
            </button>
            <button className={`${smallBtn} !px-2`} onClick={() => onAction('delete', subscription.abonnement_id)} title="Supprimer" aria-label="Supprimer">
              <FiTrash2 size={13} />
            </button>
          </>
        )}
      </div>
    </div>
  );
}

// Coque commune des modals (centrés, surfaces pleines)
function ModalShell({ title, subtitle, onClose, children, footer }: { title: string; subtitle: ReactNode; onClose: () => void; children: ReactNode; footer: ReactNode }) {
  return (
    <div className="fixed inset-0 z-[1000] flex items-center justify-center bg-black/40 p-5 animate-[abFade_0.2s]" onClick={onClose}>
      <div className="w-full max-w-[460px] rounded-2xl border border-[#E7E7E4] bg-white animate-[abUp_0.3s_cubic-bezier(0.22,1,0.36,1)_both]" onClick={e => e.stopPropagation()}>
        <div className="flex items-start justify-between gap-3 border-b border-[#E7E7E4] p-5 pb-4">
          <div className="min-w-0">
            <h3 className="text-[15px] font-semibold text-[#111]">{title}</h3>
            <p className="mt-1 text-[12px] text-[#71717A]">{subtitle}</p>
          </div>
          <button className={`${iconBtn} !h-7 !w-7 shrink-0`} onClick={onClose} aria-label="Fermer"><FiX size={14} /></button>
        </div>
        <div className="p-5">{children}</div>
        <div className="flex justify-end gap-2 border-t border-[#E7E7E4] p-4 pt-3">{footer}</div>
      </div>
    </div>
  );
}

// ================================================================
// MODAL — ENCAISSEMENT (réactivation gatée par un paiement enregistré)
// ================================================================

function PaiementModal({ subscription, onClose, onSuccess, onNotify }: {
  subscription: Abonnement;
  onClose: () => void;
  onSuccess: () => void;
  onNotify: (message: string, type: 'green' | 'red' | 'amber' | 'blue') => void;
}) {
  const [montant, setMontant] = useState<number>(subscription.montant_final || 0);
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
        request: {
          montant,
          moyen_paiement: moyenPaiement,
          id_etablissement: subscription.id_etablissement,
          abonnement_id: subscription.abonnement_id,
          description: description || null,
        }
      });
      if (result.success) {
        onNotify(result.message || 'Paiement enregistré et abonnement réactivé', 'green');
        onSuccess();
        onClose();
      } else {
        onNotify(result.error || "Échec de l'enregistrement du paiement", 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <ModalShell
      title="Encaisser un paiement"
      subtitle={<>{subscription.nom_etablissement} — la réactivation n'aura lieu qu'une fois ce paiement enregistré.</>}
      onClose={onClose}
      footer={
        <>
          <button className={btnLight} onClick={onClose} disabled={submitting}>Annuler</button>
          <button className={btnDark} onClick={handleSubmit} disabled={submitting}>
            {submitting ? 'Enregistrement...' : 'Encaisser et réactiver'}
          </button>
        </>
      }
    >
      <label className={label}>Montant (XOF)</label>
      <input type="number" value={montant} onChange={e => setMontant(parseInt(e.target.value) || 0)} className={`${field} mb-4`} />

      <label className={label}>Moyen de paiement</label>
      <select value={moyenPaiement} onChange={e => setMoyenPaiement(e.target.value)} className={`${field} mb-4 cursor-pointer`}>
        <option value="ESPECES">Espèces</option>
        <option value="MTN_MONEY">MTN Money</option>
        <option value="AIRTELL_MONEY">Airtel Money</option>
        <option value="ORANGE_MONEY">Orange Money</option>
        <option value="CARTE">Carte</option>
        <option value="WAVE">Wave</option>
      </select>

      <label className={label}>Note (optionnel)</label>
      <input type="text" value={description} onChange={e => setDescription(e.target.value)} className={field} />
    </ModalShell>
  );
}

// ================================================================
// MODAL — MONTÉE DE GAMME
// ================================================================

function UpgradeModal({ subscription, onClose, onSuccess, onNotify }: {
  subscription: Abonnement;
  onClose: () => void;
  onSuccess: () => void;
  onNotify: (message: string, type: 'green' | 'red' | 'amber' | 'blue') => void;
}) {
  const [offres, setOffres] = useState<Offre[]>([]);
  const [selected, setSelected] = useState<string>('');
  const [loadingOffres, setLoadingOffres] = useState(true);
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    (async () => {
      try {
        const result = await invoke<{ success: boolean; data: Offre[] }>('get_all_offres', { actifSeulement: true });
        if (result.success) {
          const rangPlanActuel = rangPlan(subscription.plan);
          const rangDureeActuelle = rangDuree(subscription.duree);
          // ✅ Proposée si plan supérieur (quelle que soit la durée), OU même plan avec engagement plus long.
          const disponibles = result.data.filter(o => {
            const rp = rangPlan(o.nom);
            if (rp > rangPlanActuel) return true;
            if (rp === rangPlanActuel && rangDuree(o.duree) > rangDureeActuelle) return true;
            return false;
          });
          setOffres(disponibles);
          if (disponibles.length > 0) setSelected(disponibles[0].offre_id);
        }
      } catch (error) {
        onNotify(`Erreur chargement des offres: ${error}`, 'red');
      } finally {
        setLoadingOffres(false);
      }
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handleSubmit = async () => {
    if (!selected) return;
    setSubmitting(true);
    try {
      const result = await invoke<{ success: boolean; message?: string; error?: string }>('changer_offre_abonnement_agence', {
        request: {
          abonnement_id: subscription.abonnement_id,
          nouvelle_offre_id: selected,
        }
      });
      if (result.success) {
        onNotify(result.message || 'Abonnement mis à niveau', 'green');
        onSuccess();
        onClose();
      } else {
        onNotify(result.error || 'Échec de la montée de gamme', 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <ModalShell
      title="Changer d'offre"
      subtitle={<>{subscription.nom_etablissement} — offre actuelle : <strong className="text-[#111]">{subscription.plan} ({getDureeLabel(subscription.duree)})</strong></>}
      onClose={onClose}
      footer={
        <>
          <button className={btnLight} onClick={onClose} disabled={submitting}>Annuler</button>
          <button className={btnDark} onClick={handleSubmit} disabled={submitting || offres.length === 0}>
            {submitting ? 'Mise à niveau...' : 'Confirmer la montée de gamme'}
          </button>
        </>
      }
    >
      {loadingOffres ? (
        <p className="text-[13px] text-[#71717A]">Chargement des offres...</p>
      ) : offres.length === 0 ? (
        <p className="text-[13px] text-[#71717A]">Aucun plan supérieur ni engagement plus long disponible pour cette offre.</p>
      ) : (
        <>
          <label className={label}>Nouvelle offre</label>
          <select value={selected} onChange={e => setSelected(e.target.value)} className={`${field} cursor-pointer`}>
            {offres.map(o => (
              <option key={o.offre_id} value={o.offre_id}>
                {o.nom} — {formatMontant(o.prix)} / {getDureeLabel(o.duree)}
              </option>
            ))}
          </select>
        </>
      )}
    </ModalShell>
  );
}

// ================================================================
// COMPOSANT PRINCIPAL
// ================================================================

export default function Abonnements({ onNotify, role }: AbonnementsProps) {
  const canManage = role === 'superadmin';
  const [loading, setLoading] = useState(true);
  const [subscriptions, setSubscriptions] = useState<Abonnement[]>([]);
  const [stats, setStats] = useState<AbonnementStats | null>(null);
  const [searchTerm, setSearchTerm] = useState('');
  const [filterStatus, setFilterStatus] = useState<string>('all');
  const [filterPlan, setFilterPlan] = useState<string>('all');

  // ✅ Abonnement ciblé par le modal de paiement (réactivation) ou de montée de gamme
  const [paiementCible, setPaiementCible] = useState<Abonnement | null>(null);
  const [upgradeCible, setUpgradeCible] = useState<Abonnement | null>(null);

  // ✅ Chargement des données depuis Tauri
  const loadData = async () => {
    setLoading(true);
    try {
      const result = await invoke<{ success: boolean; data: Abonnement[] }>('get_all_abonnements');
      if (result.success) {
        setSubscriptions(result.data);
      }

      const statsResult = await invoke<{ success: boolean; data: AbonnementStats }>('get_abonnement_stats');
      if (statsResult.success) {
        setStats(statsResult.data);
      }
    } catch (error) {
      console.error('❌ Erreur chargement:', error);
      onNotify('Erreur lors du chargement des abonnements', 'red');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  // ✅ Calcul des statistiques locales (fallback si stats est null)
  const localStats = stats || {
    total: subscriptions.length,
    actif: subscriptions.filter(s => s.statut === 'ACTIF').length,
    suspendu: subscriptions.filter(s => s.statut === 'SUSPENDU').length,
    expire: subscriptions.filter(s => s.statut === 'EXPIRE').length,
    annule: subscriptions.filter(s => s.statut === 'ANNULE').length,
    plans: {}
  };

  // MRR (revenu mensuel récurrent)
  const mrr = subscriptions
    .filter(s => s.statut === 'ACTIF')
    .reduce((acc, s) => acc + s.montant_final, 0);

  // ✅ Filtrage des abonnements (recherche par nom d'établissement)
  const filteredSubscriptions = subscriptions.filter(sub => {
    const matchesSearch = sub.nom_etablissement?.toLowerCase().includes(searchTerm.toLowerCase()) || false;
    const matchesStatus = filterStatus === 'all' || sub.statut === filterStatus;
    const matchesPlan = filterPlan === 'all' || sub.plan === filterPlan;
    return matchesSearch && matchesStatus && matchesPlan;
  });

  // Options des filtres
  const statusOptions = [
    { value: 'all', label: 'Tous les statuts' },
    { value: 'ACTIF', label: 'Actifs' },
    { value: 'SUSPENDU', label: 'Suspendus' },
    { value: 'EXPIRE', label: 'Expirés' },
    { value: 'ANNULE', label: 'Annulés' },
    { value: 'EN_ATTENTE_PAIEMENT', label: 'En attente' },
  ];
  const planOptions = [
    { value: 'all', label: 'Tous les plans' },
    ...Array.from(new Set(subscriptions.map(s => s.plan))).map(p => ({ value: p, label: p })),
  ];

  // ✅ Actions via Tauri
  //
  // ⚠️ 'suspend'/'cancel' appellent les commandes "_agence", qui écrivent
  // DIRECTEMENT dans PostgreSQL (base partagée avec Djedje).
  //
  // ⚠️ 'reactivate' n'appelle PLUS jamais la réactivation directement : elle
  // ouvre le modal du module de caisse, qui n'autorise la réactivation
  // qu'après enregistrement d'un paiement (anti-fraude).
  const handleAction = async (action: string, abonnement_id: string) => {
    const sub = subscriptions.find(s => s.abonnement_id === abonnement_id) || null;
    try {
      switch (action) {
        case 'cancel': {
          await invoke('annuler_abonnement_agence', { abonnementId: abonnement_id });
          onNotify('Abonnement annulé avec succès', 'red');
          loadData();
          break;
        }
        case 'suspend': {
          await invoke('suspendre_abonnement_agence', { abonnementId: abonnement_id });
          onNotify('Abonnement suspendu', 'amber');
          loadData();
          break;
        }
        case 'reactivate': {
          setPaiementCible(sub);
          break;
        }
        case 'upgrade': {
          setUpgradeCible(sub);
          break;
        }
        case 'view': {
          onNotify(`Détails de l'abonnement ${abonnement_id}`, 'blue');
          break;
        }
        case 'edit': {
          onNotify(`Modification de l'abonnement ${abonnement_id}`, 'blue');
          break;
        }
        case 'delete': {
          // TODO: Implémenter la suppression
          onNotify(`Suppression de l'abonnement ${abonnement_id}`, 'red');
          break;
        }
        case 'remind': {
          onNotify(`Rappel envoyé pour l'abonnement ${abonnement_id}`, 'amber');
          break;
        }
        default: {
          onNotify(`Action "${action}" sur l'abonnement ${abonnement_id}`, 'blue');
        }
      }
    } catch (error) {
      console.error('❌ Erreur action:', error);
      onNotify(`Erreur: ${error}`, 'red');
    }
  };

  // ✅ Nouvel abonnement
  const handleNewSubscription = async () => {
    // TODO: Ouvrir un modal de création
    onNotify('Création d\'un nouvel abonnement', 'blue');
  };

  // ✅ Synchronisation
  const handleSync = async () => {
    onNotify('Synchronisation des données...', 'blue');
    await loadData();
    onNotify('Synchronisation terminée', 'green');
  };

  // ✅ Export
  const handleExport = async () => {
    try {
      // TODO: Implémenter l'export CSV/PDF
      onNotify('Export en cours...', 'blue');
      setTimeout(() => {
        onNotify('Export terminé', 'green');
      }, 1500);
    } catch (error) {
      onNotify(`Erreur export: ${error}`, 'red');
    }
  };

  if (loading) {
    return (
      <div className="flex h-64 items-center justify-center">
        <div className="flex flex-col items-center gap-4">
          <div className="h-8 w-8 animate-spin rounded-full border-2 border-[#111] border-t-transparent" />
          <span className="text-[13px] text-[#71717A]">Chargement des abonnements...</span>
        </div>
      </div>
    );
  }

  return (
    <div className="text-[13px] text-[#111]">
      {/* En-tête */}
      <div className="mb-5 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[28px] font-semibold leading-none tracking-[-0.035em]">Abonnements</h2>
          <p className="mt-2 text-[13px] text-[#71717A]">{subscriptions.length} abonnements · {localStats.actif} actifs</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button className={btnLight} onClick={handleSync}>
            <FiRefreshCw size={14} /> Synchroniser
          </button>
          <button className={btnLight} onClick={handleExport}>
            <FiDownload size={14} /> Exporter
          </button>
          {canManage && (
            <button className={btnDark} onClick={handleNewSubscription}>
              <FiPlus size={14} /> Nouvel abonnement
            </button>
          )}
        </div>
      </div>

      {/* Statistiques : cartes séparées */}
      <div className="mb-5 grid grid-cols-4 gap-3 max-[1100px]:grid-cols-2 max-[480px]:grid-cols-1">
        <StatCard label="MRR" value={mrr} unit="FCFA" icon={FiDollarSign} />
        <StatCard label="Abonnements actifs" value={localStats.actif} icon={FiCheckCircle} />
        <StatCard label="En retard / Suspendus" value={localStats.suspendu} icon={FiAlertCircle} />
        <StatCard label="Expirés / Annulés" value={localStats.expire + localStats.annule} icon={FiXCircle} />
      </div>

      {/* Filtres et recherche */}
      <div className="relative z-20 mb-5 flex flex-wrap items-center gap-2.5">
        <div className="flex min-w-[240px] flex-1 items-center gap-2.5 rounded-[10px] border border-[#E7E7E4] bg-white px-3.5 py-2 transition-colors focus-within:border-[#111] sm:max-w-[320px]">
          <span className="text-[#A1A1AA]"><FiSearch size={15} /></span>
          <input
            type="text"
            placeholder="Rechercher un établissement..."
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
            className="w-full border-none bg-transparent text-[13px] text-[#111] outline-none placeholder:text-[#A1A1AA]"
          />
        </div>
        <SelectBox value={filterStatus} onChange={setFilterStatus} options={statusOptions} />
        <SelectBox value={filterPlan} onChange={setFilterPlan} options={planOptions} />
        <div className="flex-1" />
        <span className="text-[12px] text-[#71717A]">{filteredSubscriptions.length} résultat{filteredSubscriptions.length !== 1 ? 's' : ''}</span>
      </div>

      {/* Grille des abonnements */}
      {filteredSubscriptions.length > 0 ? (
        <div className="mb-5 grid grid-cols-[repeat(auto-fill,minmax(340px,1fr))] gap-3 max-[768px]:grid-cols-1">
          {filteredSubscriptions.map((sub, i) => (
            <SubscriptionCard
              key={sub.abonnement_id}
              subscription={sub}
              onAction={handleAction}
              role={role}
              index={i}
            />
          ))}
        </div>
      ) : (
        <div className="mb-5 flex flex-col items-center justify-center rounded-2xl border border-dashed border-[#CFCFCA] bg-white py-16 text-center">
          <span className="mb-3 flex h-10 w-10 items-center justify-center rounded-xl border border-[#E7E7E4] text-[#A1A1AA]"><FiCreditCard size={18} /></span>
          <p className="text-[14px] font-medium text-[#111]">Aucun abonnement trouvé</p>
          <p className="mt-1 text-[12px] text-[#71717A]">Essayez de modifier vos filtres de recherche.</p>
        </div>
      )}

      {/* Pagination simple */}
      <div className="flex items-center justify-between gap-3 py-2 max-[768px]:flex-col max-[768px]:items-start">
        <span className="text-[12px] text-[#71717A]">
          Affichage de {filteredSubscriptions.length} sur {subscriptions.length} abonnements
        </span>
        <div className="flex gap-1.5">
          <button className={`${btnLight} !h-8 !px-3 !text-[12px]`} disabled>Précédent</button>
          <button className={`${btnDark} !h-8 !px-3 !text-[12px]`}>1</button>
          <button className={`${btnLight} !h-8 !px-3 !text-[12px]`}>2</button>
          <button className={`${btnLight} !h-8 !px-3 !text-[12px]`}>3</button>
          <button className={`${btnLight} !h-8 !px-3 !text-[12px]`}>Suivant</button>
        </div>
      </div>

      {paiementCible && (
        <PaiementModal
          subscription={paiementCible}
          onClose={() => setPaiementCible(null)}
          onSuccess={loadData}
          onNotify={onNotify}
        />
      )}

      {upgradeCible && (
        <UpgradeModal
          subscription={upgradeCible}
          onClose={() => setUpgradeCible(null)}
          onSuccess={loadData}
          onNotify={onNotify}
        />
      )}

      <style>{`
        @keyframes abFade { from { opacity: 0; } to { opacity: 1; } }
        @keyframes abUp {
          from { opacity: 0; transform: translateY(14px); }
          to   { opacity: 1; transform: translateY(0); }
        }
        @media (prefers-reduced-motion: reduce) {
          [class*="animate-[ab"] { animation: none !important; }
        }
      `}</style>
    </div>
  );
}