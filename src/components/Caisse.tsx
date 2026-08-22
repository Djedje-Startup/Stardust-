// frontend/src/components/Caisse.tsx
//
// Module de caisse — historique simple des entrées (paiements reçus à
// l'agence) et sorties (dépenses). Les entrées liées à la réactivation d'un
// abonnement se font depuis la page Abonnements (bouton "Encaisser &
// réactiver") ; ce module permet en plus les entrées libres (acomptes,
// régularisations) et les sorties.
import { useState, useEffect } from 'react';
import {
  FiDollarSign, FiArrowDownCircle, FiArrowUpCircle, FiRefreshCw, FiPlus,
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

function formatMontant(montant: number): string {
  return `${montant.toLocaleString()} XOF`;
}

function formatDate(dateStr: string): string {
  const date = new Date(dateStr);
  return date.toLocaleString('fr-FR', { day: '2-digit', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });
}

function StatCard({ label, value, color, icon: Icon }: { label: string; value: string; color: string; icon: React.ElementType }) {
  return (
    <div className="bg-[#0d1117] p-5 border-l-[3px]" style={{ borderLeftColor: color }}>
      <div className="flex items-center justify-between mb-3">
        <span className="text-[11px] font-semibold tracking-[0.8px] uppercase text-[#484f58]">{label}</span>
        <div className="w-8 h-8 flex items-center justify-center" style={{ background: `${color}20`, color }}>
          <Icon size={18} />
        </div>
      </div>
      <span className="text-[26px] font-light tracking-[-1px] text-[#e6edf3] leading-none font-['DM_Mono']">{value}</span>
    </div>
  );
}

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
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-50 p-4" onClick={onClose}>
      <div className="bg-[#0d1117] border border-[#21262d] w-full max-w-md p-6" onClick={e => e.stopPropagation()}>
        <h3 className="text-base font-semibold mb-4 text-[#e6edf3]">Nouvelle sortie de caisse</h3>

        <label className="block text-[11px] uppercase tracking-[0.8px] text-[#484f58] mb-1">Montant (XOF)</label>
        <input
          type="number"
          value={montant}
          onChange={e => setMontant(parseInt(e.target.value) || 0)}
          className="w-full h-10 px-3 mb-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
        />

        <label className="block text-[11px] uppercase tracking-[0.8px] text-[#484f58] mb-1">Motif</label>
        <input
          type="text"
          value={motif}
          onChange={e => setMotif(e.target.value)}
          placeholder="Ex: Fournitures, transport..."
          className="w-full h-10 px-3 mb-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
        />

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
            className="px-4 py-2 text-[13px] bg-[#f85149] text-white font-medium disabled:opacity-50"
            onClick={handleSubmit}
            disabled={submitting}
          >
            {submitting ? 'Enregistrement...' : 'Enregistrer la sortie'}
          </button>
        </div>
      </div>
    </div>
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
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-50 p-4" onClick={onClose}>
      <div className="bg-[#0d1117] border border-[#21262d] w-full max-w-md p-6" onClick={e => e.stopPropagation()}>
        <h3 className="text-base font-semibold mb-1 text-[#e6edf3]">Nouvelle entrée libre</h3>
        <p className="text-[13px] text-[#8b949e] mb-4">
          Pour un paiement d'abonnement (avec réactivation automatique), utilisez plutôt le bouton
          « Encaisser &amp; réactiver » depuis la page Abonnements.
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
            {submitting ? 'Enregistrement...' : "Enregistrer l'entrée"}
          </button>
        </div>
      </div>
    </div>
  );
}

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
  }, []);

  return (
    <div className="animate-[pageEnter_0.4s_ease]">
      <div className="flex items-center justify-between mb-6">
        <div>
          <h2 className="text-xl font-semibold tracking-[-0.5px] mb-1">Caisse</h2>
          <p className="flex items-center gap-1.5 text-[13px] text-[#484f58]">
            <FiDollarSign size={12} />
            {mouvements.length} mouvements
          </p>
        </div>
        <div className="flex gap-2">
          <button
            className="inline-flex items-center gap-2 px-4 py-2 text-[13px] font-medium border border-[#21262d] bg-transparent text-[#8b949e] hover:border-[#30363d] hover:text-[#e6edf3]"
            onClick={loadData}
          >
            <FiRefreshCw size={14} className={loading ? 'animate-spin' : ''} /> Actualiser
          </button>
          <button
            className="inline-flex items-center gap-2 px-4 py-2 text-[13px] font-medium border border-[#39d353] bg-transparent text-[#39d353] hover:bg-[#39d353] hover:text-black"
            onClick={() => setShowEntree(true)}
          >
            <FiPlus size={14} /> Entrée libre
          </button>
          <button
            className="inline-flex items-center gap-2 px-4 py-2 text-[13px] font-medium border border-[#f85149] bg-transparent text-[#f85149] hover:bg-[#f85149] hover:text-white"
            onClick={() => setShowSortie(true)}
          >
            <FiPlus size={14} /> Sortie
          </button>
        </div>
      </div>

      <div className="grid grid-cols-3 gap-px bg-[#21262d] border border-[#21262d] mb-6 max-[768px]:grid-cols-1">
        <StatCard label="Total entrées" value={formatMontant(stats.total_entrees)} color="#39d353" icon={FiArrowDownCircle} />
        <StatCard label="Total sorties" value={formatMontant(stats.total_sorties)} color="#f85149" icon={FiArrowUpCircle} />
        <StatCard label="Solde" value={formatMontant(stats.solde)} color="#388bfd" icon={FiDollarSign} />
      </div>

      <div className="bg-[#0d1117] border border-[#21262d] overflow-x-auto">
        <table className="w-full text-[13px]">
          <thead>
            <tr className="border-b border-[#21262d] text-left text-[11px] uppercase tracking-[0.8px] text-[#484f58]">
              <th className="p-3">Date</th>
              <th className="p-3">Type</th>
              <th className="p-3">Montant</th>
              <th className="p-3">Moyen / Motif</th>
              <th className="p-3">Réactivation</th>
              <th className="p-3">Note</th>
            </tr>
          </thead>
          <tbody>
            {mouvements.map(m => (
              <tr key={m.mouvement_id} className="border-b border-[#21262d] last:border-0">
                <td className="p-3 text-[#8b949e] whitespace-nowrap">{formatDate(m.created_at)}</td>
                <td className="p-3">
                  <span className={`inline-flex items-center gap-1 ${m.type_mouvement === 'ENTREE' ? 'text-[#39d353]' : 'text-[#f85149]'}`}>
                    {m.type_mouvement === 'ENTREE' ? <FiArrowDownCircle size={14} /> : <FiArrowUpCircle size={14} />}
                    {m.type_mouvement === 'ENTREE' ? 'Entrée' : 'Sortie'}
                  </span>
                </td>
                <td className="p-3 font-['DM_Mono'] text-[#e6edf3]">{formatMontant(m.montant)}</td>
                <td className="p-3 text-[#8b949e]">{m.moyen_paiement || m.motif || '—'}</td>
                <td className="p-3">
                  {m.reactivation_demandee ? (
                    <span className={m.reactivation_statut === 'REUSSIE' ? 'text-[#39d353]' : 'text-[#f85149]'}>
                      {m.reactivation_statut === 'REUSSIE' ? 'Réussie' : 'Échouée'}
                    </span>
                  ) : (
                    <span className="text-[#484f58]">—</span>
                  )}
                </td>
                <td className="p-3 text-[#8b949e]">{m.description || '—'}</td>
              </tr>
            ))}
          </tbody>
        </table>

        {mouvements.length === 0 && !loading && (
          <div className="text-center p-12 text-[#484f58]">
            <FiDollarSign size={48} className="mx-auto mb-4 opacity-50" />
            <p>Aucun mouvement de caisse pour l'instant</p>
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
        @keyframes pageEnter {
          from { opacity: 0; transform: translateY(20px); }
          to { opacity: 1; transform: translateY(0); }
        }
      `}</style>
    </div>
  );
}
