// frontend/src/components/Abonnements.tsx
import { useState, useEffect } from 'react';
import { 
  FiCreditCard, FiPlus, FiRefreshCw, FiDollarSign, 
  FiUsers, FiClock, FiXCircle, FiCheckCircle,
  FiAlertCircle, FiCalendar, FiTrendingUp, FiSearch,
  FiFilter, FiMoreVertical, FiSend, FiPauseCircle,
  FiPlayCircle, FiDownload, FiEye, FiEdit2, FiTrash2
} from 'react-icons/fi';
import { BiBuildings } from 'react-icons/bi';
import { invoke } from '@tauri-apps/api/core';

// ================================================================
// TYPES
// ================================================================

interface Abonnement {
  abonnement_id: string;
  id_etablissement: string;
  nom_etablissement: string;  // ✅ AJOUTÉ - Nom déchiffré de l'établissement
  licence_id: string;
  offre_id?: string;
  plan: string;  // ✅ Changé de 'BASIC' | 'PREMIUM' | 'ENTERPRISE' à string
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
  plans: Record<string, number>;  // ✅ Changé pour être dynamique
}

interface StatusBadgeProps {
  status: Abonnement['statut'];
}

interface StatCardProps {
  label: string;
  value: string | number;
  unit?: string;
  color: string;
  icon: React.ElementType;
  trend?: {
    value: number;
    positive: boolean;
  };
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

// ✅ Ordre des durées — sert à proposer, en plus des plans supérieurs, les
// offres du MÊME plan mais avec un engagement plus long (ex: Golden Mensuel
// -> Golden Trimestriel/Annuel). Avant ce correctif, seules les offres d'un
// plan strictement supérieur étaient proposées : passer de "Golden Mensuel"
// à "Golden Trimestriel" affichait "Aucune offre supérieure disponible."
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

function getStatusConfig(status: Abonnement['statut']) {
  const configs = {
    'ACTIF': { 
      bg: 'bg-[rgba(57,211,83,0.15)]', 
      text: 'text-[#39d353]', 
      border: 'border-[rgba(57,211,83,0.3)]',
      icon: FiCheckCircle
    },
    'SUSPENDU': { 
      bg: 'bg-[rgba(227,179,65,0.15)]', 
      text: 'text-[#e3b341]', 
      border: 'border-[rgba(227,179,65,0.3)]',
      icon: FiPauseCircle
    },
    'EXPIRE': { 
      bg: 'bg-[rgba(248,81,73,0.15)]', 
      text: 'text-[#f85149]', 
      border: 'border-[rgba(248,81,73,0.3)]',
      icon: FiAlertCircle
    },
    'ANNULE': { 
      bg: 'bg-[#1c2330]', 
      text: 'text-[#484f58]', 
      border: 'border-[#21262d]',
      icon: FiXCircle
    },
    'EN_ATTENTE_PAIEMENT': { 
      bg: 'bg-[rgba(56,139,253,0.15)]', 
      text: 'text-[#388bfd]', 
      border: 'border-[rgba(56,139,253,0.3)]',
      icon: FiClock
    }
  };
  return configs[status] || configs['ACTIF'];
}

// ✅ Fonction pour obtenir la config du plan (dynamique)
function getPlanConfig(plan: string) {
  const lowerPlan = plan.toLowerCase();
  if (lowerPlan === 'basic' || lowerPlan === 'basique') {
    return { bg: 'bg-[#1c2330]', text: 'text-[#484f58]', border: 'border-[#21262d]', icon: FiCreditCard };
  }
  if (lowerPlan === 'premium') {
    return { bg: 'bg-[rgba(57,211,83,0.15)]', text: 'text-[#39d353]', border: 'border-[rgba(57,211,83,0.3)]', icon: FiTrendingUp };
  }
  if (lowerPlan === 'gold' || lowerPlan === 'enterprise') {
    return { bg: 'bg-[rgba(56,139,253,0.15)]', text: 'text-[#388bfd]', border: 'border-[rgba(56,139,253,0.3)]', icon: BiBuildings };
  }
  return { bg: 'bg-[#1c2330]', text: 'text-[#484f58]', border: 'border-[#21262d]', icon: FiCreditCard };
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

// ================================================================
// COMPOSANTS
// ================================================================

function StatusBadge({ status }: StatusBadgeProps) {
  const config = getStatusConfig(status);
  const Icon = config.icon;

  return (
    <span className={`inline-flex items-center gap-1.5 px-2.5 py-1 text-[11px] font-medium tracking-[0.3px] whitespace-nowrap border animate-[badgeAppear_0.3s_ease] ${config.bg} ${config.text} ${config.border}`}>
      <Icon size={12} className="animate-[iconSpin_0.3s_ease]" />
      {getStatusLabel(status)}
    </span>
  );
}

function PlanBadge({ plan }: { plan: string }) {
  const config = getPlanConfig(plan);
  const Icon = config.icon;

  return (
    <span className={`inline-flex items-center gap-1.5 px-2.5 py-1 text-[11px] font-medium whitespace-nowrap border ${config.bg} ${config.text} ${config.border}`}>
      <Icon size={12} />
      {plan}
    </span>
  );
}

function DureeBadge({ duree }: { duree: Abonnement['duree'] }) {
  return (
    <span className="inline-flex items-center gap-1.5 px-2.5 py-1 text-[11px] font-medium whitespace-nowrap border bg-[rgba(139,148,158,0.1)] text-[#8b949e] border-[#21262d]">
      <FiClock size={12} />
      {getDureeLabel(duree)}
    </span>
  );
}

function StatCard({ label, value, unit = '', color, icon: Icon, trend }: StatCardProps) {
  return (
    <div className={`bg-[#0d1117] p-5 relative overflow-hidden border-l-[3px] transition-all duration-300 hover:-translate-y-0.5 hover:shadow-[0_8px_20px_rgba(0,0,0,0.3)] animate-[statAppear_0.5s_ease]`} style={{ borderLeftColor: color }}>
      <div className="flex items-center justify-between mb-3">
        <span className="text-[11px] font-semibold tracking-[0.8px] uppercase text-[#484f58]">{label}</span>
        <div className="w-8 h-8 flex items-center justify-center transition-transform duration-300" style={{ background: `${color}20`, color }}>
          <Icon size={18} />
        </div>
      </div>
      <div className="flex items-baseline gap-1 mb-2">
        <span className="text-[32px] font-light tracking-[-1px] text-[#e6edf3] leading-none">{typeof value === 'number' ? value.toLocaleString() : value}</span>
        {unit && <span className="text-sm text-[#484f58]">{unit}</span>}
      </div>
      {trend && (
        <div className={`flex items-center gap-1 text-xs ${trend.positive ? 'text-[#39d353]' : 'text-[#f85149]'}`}>
          <FiTrendingUp size={12} style={{ transform: trend.positive ? 'none' : 'rotate(180deg)' }} />
          <span>{trend.value}% ce mois</span>
        </div>
      )}
      <div className="absolute bottom-0 left-0 right-0 h-0.5 animate-[stripeExpand_0.5s_ease_forwards_0.2s]" style={{ background: color, transformOrigin: 'left' }} />
    </div>
  );
}

function SubscriptionCard({ subscription, onAction, role }: { subscription: Abonnement; onAction: (action: string, id: string) => void; role: 'superadmin' | 'admin' | 'receptionniste'; }) {
  const canManage = role === 'superadmin';
  const canReactivate = role === 'superadmin' || role === 'receptionniste';
  return (
    <div className="bg-[#0d1117] border border-[#21262d] flex flex-col transition-all duration-300 hover:-translate-y-0.5 hover:border-[#30363d] hover:shadow-[0_8px_20px_rgba(0,0,0,0.2)] animate-[cardAppear_0.3s_ease_forwards] opacity-0">
      <div className="p-4 border-b border-[#21262d] flex items-start justify-between">
        <div className="flex gap-3">
          <div className="w-10 h-10 bg-[#1c2330] border border-[#21262d] flex items-center justify-center font-semibold text-base text-[#388bfd] transition-all duration-200">
            {subscription.nom_etablissement?.charAt(0) || '?'}  {/* ✅ Utiliser le nom */}
          </div>
          <div>
            <h3 className="text-[15px] font-semibold mb-1">
              {subscription.nom_etablissement || 'Établissement inconnu'}  {/* ✅ Afficher le nom */}
            </h3>
            <div className="flex items-center gap-1.5 flex-wrap">
              <PlanBadge plan={subscription.plan} />
              <DureeBadge duree={subscription.duree} />
            </div>
          </div>
        </div>
        <button 
          className="bg-transparent border border-[#21262d] w-8 h-8 flex items-center justify-center text-[#8b949e] cursor-pointer transition-all duration-200 hover:bg-[#161b22] hover:border-[#30363d] hover:text-[#e6edf3]"
          onClick={() => onAction('menu', subscription.abonnement_id)}
        >
          <FiMoreVertical size={16} />
        </button>
      </div>

      <div className="p-4 flex-1">
        <div className="mb-4 pb-4 border-b border-[#21262d]">
          <span className="block text-[11px] uppercase tracking-[0.8px] text-[#484f58] mb-1">Montant</span>
          <span className="text-lg font-semibold text-[#e6edf3] font-['DM_Mono']">
            {formatMontant(subscription.montant_final, subscription.devise)}
          </span>
          {subscription.montant_remise > 0 && (
            <span className="ml-2 text-xs text-[#39d353]">
              -{Math.round((subscription.montant_remise / subscription.montant_original) * 100)}%
            </span>
          )}
        </div>

        <div className="flex flex-col gap-3 mb-4">
          <div className="flex items-center gap-3 text-[#8b949e]">
            <FiCalendar size={14} className="text-[#484f58]" />
            <div className="flex-1">
              <span className="block text-[11px] text-[#484f58] mb-0.5">Début</span>
              <span className="text-[13px] font-medium text-[#e6edf3]">{formatDate(subscription.date_debut)}</span>
            </div>
          </div>
          <div className="flex items-center gap-3 text-[#8b949e]">
            <FiClock size={14} className="text-[#484f58]" />
            <div className="flex-1">
              <span className="block text-[11px] text-[#484f58] mb-0.5">Prochaine facturation</span>
              <span className="text-[13px] font-medium text-[#e6edf3]">
                {subscription.date_prochain_paiement ? formatDate(subscription.date_prochain_paiement) : '—'}
              </span>
            </div>
          </div>
          {subscription.date_fin && (
            <div className="flex items-center gap-3 text-[#8b949e]">
              <FiXCircle size={14} className="text-[#484f58]" />
              <div className="flex-1">
                <span className="block text-[11px] text-[#484f58] mb-0.5">Date fin</span>
                <span className="text-[13px] font-medium text-[#e6edf3]">{formatDate(subscription.date_fin)}</span>
              </div>
            </div>
          )}
          <div className="flex items-center gap-3 text-[#8b949e]">
            <FiRefreshCw size={14} className="text-[#484f58]" />
            <div className="flex-1">
              <span className="block text-[11px] text-[#484f58] mb-0.5">Renouvellement</span>
              <span className="text-[13px] font-medium text-[#e6edf3]">
                {subscription.renouvellement_auto ? 'Automatique' : 'Manuel'}
              </span>
            </div>
          </div>
        </div>

        <div className="mt-3">
          <StatusBadge status={subscription.statut} />
        </div>
      </div>

      <div className="p-4 border-t border-[#21262d] bg-[#161b22]">
        <div className="flex flex-wrap gap-2">
          <button 
            className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-[#21262d] bg-[#0d1117] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:-translate-y-0.5 hover:bg-[#388bfd] hover:border-[#388bfd] hover:text-white"
            onClick={() => onAction('view', subscription.abonnement_id)}
            title="Voir les détails"
          >
            <FiEye size={14} />
            <span>Détails</span>
          </button>
          
          {canManage && subscription.statut === 'ACTIF' && (
            <>
              <button
                className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-[#21262d] bg-[#0d1117] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:-translate-y-0.5 hover:bg-[#f85149] hover:border-[#f85149] hover:text-white"
                onClick={() => onAction('suspend', subscription.abonnement_id)}
                title="Suspendre l'abonnement"
              >
                <FiPauseCircle size={14} />
                <span>Suspendre</span>
              </button>
              <button
                className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-[#21262d] bg-[#0d1117] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:-translate-y-0.5 hover:bg-[#f85149] hover:border-[#f85149] hover:text-white"
                onClick={() => onAction('cancel', subscription.abonnement_id)}
                title="Annuler l'abonnement"
              >
                <FiXCircle size={14} />
                <span>Annuler</span>
              </button>
            </>
          )}

          {canManage && (subscription.statut === 'ACTIF' || subscription.statut === 'SUSPENDU') && (
            <button
              className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-[#21262d] bg-[#0d1117] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:-translate-y-0.5 hover:bg-[#388bfd] hover:border-[#388bfd] hover:text-white"
              onClick={() => onAction('upgrade', subscription.abonnement_id)}
              title="Changer d'offre"
            >
              <FiTrendingUp size={14} />
              <span>Changer d'offre</span>
            </button>
          )}

          {canReactivate && (subscription.statut === 'SUSPENDU' || subscription.statut === 'EXPIRE') && (
            <button
              className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-[#21262d] bg-[#0d1117] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:-translate-y-0.5 hover:bg-[#39d353] hover:border-[#39d353] hover:text-black"
              onClick={() => onAction('reactivate', subscription.abonnement_id)}
              title="Enregistrer le paiement et réactiver l'abonnement"
            >
              <FiPlayCircle size={14} />
              <span>Encaisser &amp; réactiver</span>
            </button>
          )}

          {canManage && subscription.statut === 'EN_ATTENTE_PAIEMENT' && (
            <button
              className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-[#21262d] bg-[#0d1117] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:-translate-y-0.5 hover:bg-[#e3b341] hover:border-[#e3b341] hover:text-black"
              onClick={() => onAction('remind', subscription.abonnement_id)}
              title="Envoyer un rappel"
            >
              <FiSend size={14} />
              <span>Relancer</span>
            </button>
          )}

          {canManage && (
            <>
              <button
                className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-[#21262d] bg-[#0d1117] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:-translate-y-0.5 hover:bg-[#388bfd] hover:border-[#388bfd] hover:text-white"
                onClick={() => onAction('edit', subscription.abonnement_id)}
                title="Modifier"
              >
                <FiEdit2 size={14} />
              </button>

              <button
                className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-[#21262d] bg-[#0d1117] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:-translate-y-0.5 hover:bg-[#f85149] hover:border-[#f85149] hover:text-white"
                onClick={() => onAction('delete', subscription.abonnement_id)}
                title="Supprimer"
              >
                <FiTrash2 size={14} />
              </button>
            </>
          )}
        </div>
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
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-50 p-4" onClick={onClose}>
      <div className="bg-[#0d1117] border border-[#21262d] w-full max-w-md p-6" onClick={e => e.stopPropagation()}>
        <h3 className="text-base font-semibold mb-1 text-[#e6edf3]">Encaisser un paiement</h3>
        <p className="text-[13px] text-[#8b949e] mb-4">
          {subscription.nom_etablissement} — la réactivation n'aura lieu qu'une fois ce paiement enregistré.
        </p>

        <label className="block text-[11px] uppercase tracking-[0.8px] text-[#484f58] mb-1">Montant (XOF)</label>
        <input
          type="number"
          value={montant}
          onChange={e => setMontant(parseInt(e.target.value) || 0)}
          className="w-full h-10 px-3 mb-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
        />

        <label className="block text-[11px] uppercase tracking-[0.8px] text-[#484f58] mb-1">Moyen de paiement</label>
        <select
          value={moyenPaiement}
          onChange={e => setMoyenPaiement(e.target.value)}
          className="w-full h-10 px-3 mb-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
        >
          <option value="ESPECES">Espèces</option>
          <option value="MTN_MONEY">MTN Money</option>
          <option value="AIRTELL_MONEY">Airtel Money</option>
          <option value="ORANGE_MONEY">Orange Money</option>
          <option value="CARTE">Carte</option>
          <option value="WAVE">Wave</option>
        </select>

        <label className="block text-[11px] uppercase tracking-[0.8px] text-[#484f58] mb-1">Note (optionnel)</label>
        <input
          type="text"
          value={description}
          onChange={e => setDescription(e.target.value)}
          className="w-full h-10 px-3 mb-5 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
        />

        <div className="flex justify-end gap-2">
          <button className="px-4 py-2 text-[13px] border border-[#21262d] text-[#8b949e] hover:text-[#e6edf3]" onClick={onClose} disabled={submitting}>
            Annuler
          </button>
          <button
            className="px-4 py-2 text-[13px] bg-[#39d353] text-black font-medium disabled:opacity-50"
            onClick={handleSubmit}
            disabled={submitting}
          >
            {submitting ? 'Enregistrement...' : 'Encaisser et réactiver'}
          </button>
        </div>
      </div>
    </div>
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
          // ✅ Une offre est proposée si elle est d'un plan supérieur (quelle
          // que soit la durée), OU du même plan avec un engagement plus long.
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
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-50 p-4" onClick={onClose}>
      <div className="bg-[#0d1117] border border-[#21262d] w-full max-w-md p-6" onClick={e => e.stopPropagation()}>
        <h3 className="text-base font-semibold mb-1 text-[#e6edf3]">Changer d'offre</h3>
        <p className="text-[13px] text-[#8b949e] mb-4">
          {subscription.nom_etablissement} — offre actuelle : <strong className="text-[#e6edf3]">{subscription.plan} ({getDureeLabel(subscription.duree)})</strong>
        </p>

        {loadingOffres ? (
          <p className="text-[13px] text-[#8b949e] mb-4">Chargement des offres...</p>
        ) : offres.length === 0 ? (
          <p className="text-[13px] text-[#8b949e] mb-4">Aucun plan supérieur ni engagement plus long disponible pour cette offre.</p>
        ) : (
          <select
            value={selected}
            onChange={e => setSelected(e.target.value)}
            className="w-full h-10 px-3 mb-5 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
          >
            {offres.map(o => (
              <option key={o.offre_id} value={o.offre_id}>
                {o.nom} — {formatMontant(o.prix)} / {getDureeLabel(o.duree)}
              </option>
            ))}
          </select>
        )}

        <div className="flex justify-end gap-2">
          <button className="px-4 py-2 text-[13px] border border-[#21262d] text-[#8b949e] hover:text-[#e6edf3]" onClick={onClose} disabled={submitting}>
            Annuler
          </button>
          <button
            className="px-4 py-2 text-[13px] bg-[#388bfd] text-white font-medium disabled:opacity-50"
            onClick={handleSubmit}
            disabled={submitting || offres.length === 0}
          >
            {submitting ? 'Mise à niveau...' : 'Confirmer la montée de gamme'}
          </button>
        </div>
      </div>
    </div>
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

  // ✅ Abonnement ciblé par le modal de paiement (réactivation) ou de montée
  // de gamme actuellement ouvert (null = aucun modal ouvert).
  const [paiementCible, setPaiementCible] = useState<Abonnement | null>(null);
  const [upgradeCible, setUpgradeCible] = useState<Abonnement | null>(null);

  // ✅ Chargement des données depuis Tauri
  const loadData = async () => {
    setLoading(true);
    try {
      // Charger les abonnements
      const result = await invoke<{ success: boolean; data: Abonnement[] }>('get_all_abonnements');
      if (result.success) {
        setSubscriptions(result.data);
      }

      // Charger les statistiques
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

  // ✅ Actions via Tauri
  //
  // ⚠️ 'suspend'/'cancel' appellent désormais les commandes "_agence", qui
  // écrivent DIRECTEMENT dans PostgreSQL (base partagée avec Djedje) — c'est
  // ce qui manquait avant (l'ancien code n'appelait que `update_abonnement`,
  // qui ne touchait que le cache SQLite local).
  //
  // ⚠️ 'reactivate' n'appelle PLUS jamais la réactivation directement : elle
  // ouvre le modal du module de caisse, qui n'autorise la réactivation
  // qu'après enregistrement d'un paiement (anti-fraude — voir
  // `enregistrer_entree_caisse` côté backend).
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
      // Simuler un délai
      setTimeout(() => {
        onNotify('Export terminé', 'green');
      }, 1500);
    } catch (error) {
      onNotify(`Erreur export: ${error}`, 'red');
    }
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <div className="flex flex-col items-center gap-4">
          <FiRefreshCw size={32} className="text-[#388bfd] animate-spin" />
          <span className="text-[#484f58]">Chargement des abonnements...</span>
        </div>
      </div>
    );
  }

  return (
    <div className="animate-[pageEnter_0.4s_ease]">
      {/* En-tête */}
      <div className="flex items-center justify-between mb-6 opacity-0 animate-[slideUp_0.4s_ease_forwards]">
        <div>
          <h2 className="text-xl font-semibold tracking-[-0.5px] mb-1">Gestion des Abonnements</h2>
          <p className="flex items-center gap-1.5 text-[13px] text-[#484f58]">
            <FiCreditCard size={12} />
            {subscriptions.length} abonnements · {localStats.actif} actifs
          </p>
        </div>
        <div className="flex gap-2">
          <button 
            className="inline-flex items-center gap-2 px-4 py-2 text-[13px] font-medium cursor-pointer transition-all duration-200 border border-transparent bg-transparent border-[#21262d] text-[#8b949e] hover:border-[#30363d] hover:text-[#e6edf3] hover:-translate-y-0.5" 
            onClick={handleSync}
          >
            <FiRefreshCw size={14} className={loading ? 'animate-spin' : ''} /> Synchroniser
          </button>
          {canManage && (
            <button
              className="inline-flex items-center gap-2 px-4 py-2 text-[13px] font-medium cursor-pointer transition-all duration-200 border border-transparent bg-[#388bfd] text-white border-[#388bfd] hover:bg-[#58a6ff] hover:border-[#58a6ff] hover:-translate-y-0.5 hover:shadow-[0_4px_12px_rgba(56,139,253,0.3)]"
              onClick={handleNewSubscription}
            >
              <FiPlus size={14} /> Nouvel abonnement
            </button>
          )}
          <button 
            className="inline-flex items-center gap-2 px-4 py-2 text-[13px] font-medium cursor-pointer transition-all duration-200 border border-transparent bg-transparent border-[#21262d] text-[#8b949e] hover:border-[#30363d] hover:text-[#e6edf3] hover:-translate-y-0.5" 
            onClick={handleExport}
          >
            <FiDownload size={14} /> Exporter
          </button>
        </div>
      </div>

      {/* Statistiques */}
      <div className="grid grid-cols-4 gap-px bg-[#21262d] border border-[#21262d] mb-6 max-[1100px]:grid-cols-2 max-[480px]:grid-cols-1">
        <StatCard
          label="MRR"
          value={mrr}
          unit="FCFA"
          color="#388bfd"
          icon={FiDollarSign}
        />
        <StatCard
          label="Abonnements actifs"
          value={localStats.actif}
          color="#39d353"
          icon={FiCheckCircle}
        />
        <StatCard
          label="En retard / Suspendus"
          value={localStats.suspendu}
          color="#e3b341"
          icon={FiAlertCircle}
        />
        <StatCard
          label="Expirés / Annulés"
          value={localStats.expire + localStats.annule}
          color="#f85149"
          icon={FiXCircle}
        />
      </div>

      {/* Filtres et recherche */}
      <div className="flex gap-4 mb-6 flex-wrap max-[768px]:flex-col">
        <div className="flex-1 min-w-[280px] relative">
          <FiSearch className="absolute left-3 top-1/2 -translate-y-1/2 text-[#484f58]" size={16} />
          <input
            type="text"
            placeholder="Rechercher un établissement..."
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
            className="w-full h-10 pl-10 pr-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] transition-all duration-200 focus:border-[#388bfd] focus:shadow-[0_0_0_3px_rgba(56,139,253,0.1)] focus:outline-none"
          />
        </div>

        <div className="flex gap-2 max-[768px]:w-full">
          <div className="relative min-w-[160px] max-[768px]:flex-1">
            <FiFilter className="absolute left-3 top-1/2 -translate-y-1/2 text-[#484f58] pointer-events-none" size={14} />
            <select 
              className="w-full h-10 pl-9 pr-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] cursor-pointer appearance-none transition-all duration-200 focus:border-[#388bfd] focus:outline-none"
              value={filterStatus}
              onChange={(e) => setFilterStatus(e.target.value)}
            >
              <option value="all">Tous les statuts</option>
              <option value="ACTIF">Actifs</option>
              <option value="SUSPENDU">Suspendus</option>
              <option value="EXPIRE">Expirés</option>
              <option value="ANNULE">Annulés</option>
              <option value="EN_ATTENTE_PAIEMENT">En attente</option>
            </select>
          </div>

          <div className="relative min-w-[160px] max-[768px]:flex-1">
            <FiCreditCard className="absolute left-3 top-1/2 -translate-y-1/2 text-[#484f58] pointer-events-none" size={14} />
            <select 
              className="w-full h-10 pl-9 pr-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] cursor-pointer appearance-none transition-all duration-200 focus:border-[#388bfd] focus:outline-none"
              value={filterPlan}
              onChange={(e) => setFilterPlan(e.target.value)}
            >
              <option value="all">Tous les plans</option>
              <option value="Basic">Basic</option>
              <option value="Premium">Premium</option>
              <option value="Gold">Gold</option>
              <option value="Enterprise">Enterprise</option>
            </select>
          </div>
        </div>
      </div>

      {/* Grille des abonnements */}
      <div className="grid grid-cols-[repeat(auto-fill,minmax(350px,1fr))] gap-px bg-[#21262d] border border-[#21262d] mb-6 max-[768px]:grid-cols-1">
        {filteredSubscriptions.map((sub) => (
          <SubscriptionCard
            key={sub.abonnement_id}
            subscription={sub}
            onAction={handleAction}
            role={role}
          />
        ))}
      </div>

      {/* Message si aucun résultat */}
      {filteredSubscriptions.length === 0 && (
        <div className="text-center p-12 bg-[#0d1117] border border-[#21262d] text-[#484f58]">
          <FiCreditCard size={48} className="mx-auto mb-4 opacity-50" />
          <h3 className="text-base font-medium mb-2 text-[#8b949e]">Aucun abonnement trouvé</h3>
          <p className="text-[13px]">Essayez de modifier vos filtres de recherche</p>
        </div>
      )}

      {/* Pagination simple */}
      <div className="flex items-center justify-between py-4 max-[768px]:flex-col max-[768px]:gap-3 max-[768px]:items-start">
        <span className="text-xs text-[#484f58]">
          Affichage de {filteredSubscriptions.length} sur {subscriptions.length} abonnements
        </span>
        <div className="flex gap-1.5">
          <button className="px-3 py-1.5 bg-transparent border border-[#21262d] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:bg-[#1c2330] hover:border-[#30363d] hover:text-[#e6edf3] disabled:opacity-50 disabled:cursor-not-allowed" disabled>Précédent</button>
          <button className="px-3 py-1.5 bg-[#388bfd] border border-[#388bfd] text-white text-xs cursor-pointer transition-all duration-200">1</button>
          <button className="px-3 py-1.5 bg-transparent border border-[#21262d] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:bg-[#1c2330] hover:border-[#30363d] hover:text-[#e6edf3]">2</button>
          <button className="px-3 py-1.5 bg-transparent border border-[#21262d] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:bg-[#1c2330] hover:border-[#30363d] hover:text-[#e6edf3]">3</button>
          <button className="px-3 py-1.5 bg-transparent border border-[#21262d] text-[#8b949e] text-xs cursor-pointer transition-all duration-200 hover:bg-[#1c2330] hover:border-[#30363d] hover:text-[#e6edf3]">Suivant</button>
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
        @keyframes pageEnter {
          from { opacity: 0; transform: translateY(20px); }
          to { opacity: 1; transform: translateY(0); }
        }
        @keyframes slideUp {
          from { opacity: 0; transform: translateY(20px); }
          to { opacity: 1; transform: translateY(0); }
        }
        @keyframes badgeAppear {
          from { transform: scale(0.8); opacity: 0; }
          to { transform: scale(1); opacity: 1; }
        }
        @keyframes iconSpin {
          from { transform: rotate(-180deg); opacity: 0; }
          to { transform: rotate(0); opacity: 1; }
        }
        @keyframes statAppear {
          from { opacity: 0; transform: translateY(20px); }
          to { opacity: 1; transform: translateY(0); }
        }
        @keyframes stripeExpand {
          from { transform: scaleX(0); }
          to { transform: scaleX(1); }
        }
        @keyframes cardAppear {
          from { opacity: 0; transform: translateY(20px); }
          to { opacity: 1; transform: translateY(0); }
        }
        .hover\\:animate-spin:hover {
          animation: spin 1s ease infinite;
        }
        @keyframes spin {
          from { transform: rotate(0deg); }
          to { transform: rotate(360deg); }
        }
      `}</style>
    </div>
  );
}