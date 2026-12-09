// src/components/AdminPanel.tsx
// Interface d'administration des comptes (superadmin uniquement) : liste des
// utilisateurs, création avec attribution de rôle, blocage/déblocage,
// réinitialisation de mot de passe temporaire.
import { useState, useEffect } from 'react';
import {
  FiUserPlus, FiLock, FiUnlock, FiRefreshCw as FiReset, FiShield,
  FiUsers, FiMail, FiClock, FiX, FiCopy, FiCheck, FiKey, FiCloud, FiAlertTriangle
} from 'react-icons/fi';
import { invoke } from '@tauri-apps/api/core';
import type { AuthUser } from '../interfaces/Connexion';

interface StardustUser {
  id: number;
  name: string;
  email: string;
  role: 'superadmin' | 'admin' | 'receptionniste';
  status: 'active' | 'suspended' | 'pending';
  must_change_password: number;
  created_at: string;
  last_login: string | null;
  is_immutable: number;
}

interface AdminPanelProps {
  currentUser: AuthUser;
  onNotify: (message: string, type: 'green' | 'red' | 'amber' | 'blue') => void;
}

const ROLE_META: Record<StardustUser['role'], { label: string; description: string; color: string }> = {
  superadmin: { label: 'Super Admin', description: 'Accès total à Stardust', color: 'text-[#388bfd] border-[#388bfd]/40 bg-[#388bfd]/10' },
  admin: { label: 'Admin', description: "Clés d'activation, établissements, offres et abonnements (lecture)", color: 'text-[#e3b341] border-[#e3b341]/40 bg-[#e3b341]/10' },
  receptionniste: { label: 'Réceptionniste', description: 'Dashboard + réactivation des abonnements', color: 'text-[#39d353] border-[#39d353]/40 bg-[#39d353]/10' },
};

function TempPasswordModal({ email, password, onClose }: { email: string; password: string; onClose: () => void }) {
  const [copied, setCopied] = useState(false);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(password);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      /* presse-papiers indisponible — l'utilisateur peut copier manuellement */
    }
  };

  return (
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-50 p-4" onClick={onClose}>
      <div className="bg-[#0d1117] border border-[#21262d] w-full max-w-md p-6" onClick={e => e.stopPropagation()}>
        <div className="flex items-center gap-2 mb-3 text-[#39d353]">
          <FiKey size={18} />
          <h3 className="text-base font-semibold text-[#e6edf3]">Mot de passe temporaire</h3>
        </div>
        <p className="text-[13px] text-[#8b949e] mb-4">
          Communiquez ces identifiants à <strong className="text-[#e6edf3]">{email}</strong>. Ce mot de passe ne sera plus affiché — une réinitialisation du mot de passe sera exigée à la première connexion.
        </p>
        <div className="flex items-center gap-2 bg-[#161b22] border border-[#21262d] p-3 mb-5">
          <code className="flex-1 text-[14px] font-['DM_Mono'] text-[#39d353] break-all">{password}</code>
          <button
            onClick={copy}
            className="flex items-center gap-1.5 px-2.5 py-1.5 text-xs border border-[#21262d] text-[#8b949e] hover:text-[#e6edf3] hover:border-[#30363d]"
          >
            {copied ? <FiCheck size={13} /> : <FiCopy size={13} />}
            {copied ? 'Copié' : 'Copier'}
          </button>
        </div>
        <button
          className="w-full px-4 py-2 text-[13px] bg-[#388bfd] text-white font-medium"
          onClick={onClose}
        >
          J'ai noté le mot de passe
        </button>
      </div>
    </div>
  );
}

function CreateUserModal({ actingUserId, onClose, onCreated, onNotify }: {
  actingUserId: number;
  onClose: () => void;
  onCreated: (email: string, tempPassword: string) => void;
  onNotify: AdminPanelProps['onNotify'];
}) {
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [role, setRole] = useState<StardustUser['role']>('admin');
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async () => {
    if (!name.trim() || !email.trim()) {
      onNotify('Nom et email sont obligatoires', 'red');
      return;
    }
    setSubmitting(true);
    try {
      const result = await invoke<{ success: boolean; error?: string; temp_password?: string }>('create_user', {
        request: { acting_user_id: actingUserId, name: name.trim(), email: email.trim(), role }
      });
      if (result.success && result.temp_password) {
        onCreated(email.trim(), result.temp_password);
        onClose();
      } else {
        onNotify(result.error || 'Échec de la création', 'red');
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
        <div className="flex items-center justify-between mb-4">
          <h3 className="text-base font-semibold text-[#e6edf3]">Nouvel utilisateur</h3>
          <button onClick={onClose} className="text-[#484f58] hover:text-[#e6edf3]"><FiX size={18} /></button>
        </div>

        <div className="flex flex-col gap-3 mb-4">
          <div>
            <label className="block text-[11px] font-semibold tracking-[0.6px] uppercase text-[#484f58] mb-1.5">Nom complet</label>
            <input
              value={name}
              onChange={e => setName(e.target.value)}
              className="w-full h-10 px-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
              placeholder="Ex: Fatou Diallo"
            />
          </div>
          <div>
            <label className="block text-[11px] font-semibold tracking-[0.6px] uppercase text-[#484f58] mb-1.5">Email</label>
            <input
              type="email"
              value={email}
              onChange={e => setEmail(e.target.value)}
              className="w-full h-10 px-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
              placeholder="nom@stardust.com"
            />
          </div>
          <div>
            <label className="block text-[11px] font-semibold tracking-[0.6px] uppercase text-[#484f58] mb-1.5">Rôle</label>
            <select
              value={role}
              onChange={e => setRole(e.target.value as StardustUser['role'])}
              className="w-full h-10 px-3 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[13px] focus:border-[#388bfd] focus:outline-none"
            >
              <option value="admin">Admin</option>
              <option value="receptionniste">Réceptionniste</option>
              <option value="superadmin">Super Admin</option>
            </select>
            <p className="text-[11px] text-[#484f58] mt-1.5">{ROLE_META[role].description}</p>
          </div>
        </div>

        <div className="flex justify-end gap-2">
          <button className="px-4 py-2 text-[13px] border border-[#21262d] text-[#8b949e] hover:text-[#e6edf3]" onClick={onClose} disabled={submitting}>
            Annuler
          </button>
          <button
            className="px-4 py-2 text-[13px] bg-[#388bfd] text-white font-medium disabled:opacity-50"
            onClick={handleSubmit}
            disabled={submitting}
          >
            {submitting ? 'Création...' : 'Créer le compte'}
          </button>
        </div>
      </div>
    </div>
  );
}

export default function AdminPanel({ currentUser, onNotify }: AdminPanelProps) {
  const [users, setUsers] = useState<StardustUser[]>([]);
  const [loading, setLoading] = useState(true);
  const [showCreate, setShowCreate] = useState(false);
  const [tempPasswordInfo, setTempPasswordInfo] = useState<{ email: string; password: string } | null>(null);
  const [busyUserId, setBusyUserId] = useState<number | null>(null);
  const [rattrapageRunning, setRattrapageRunning] = useState(false);
  const [rattrapageStats, setRattrapageStats] = useState<{
    examinees: number; creees: number; deja_existantes: number; ignorees: number; erreurs: number;
  } | null>(null);

  // ✅ Certaines licences créées avant/pendant un incident (ex: établissement
  // en doublon côté Djedje) ont un abonnement local mais rien côté Djedje —
  // ce bouton relance `rattraper_abonnements_manquants`, qui est idempotent
  // et sans effet sur ce qui est déjà synchronisé.
  const runRattrapage = async () => {
    setRattrapageRunning(true);
    try {
      const result = await invoke<{ success: boolean; error?: string; stats?: typeof rattrapageStats }>(
        'rattraper_abonnements_manquants'
      );
      if (result.success && result.stats) {
        setRattrapageStats(result.stats);
        if (result.stats.erreurs > 0) {
          onNotify(`Rattrapage terminé avec ${result.stats.erreurs} erreur(s) — voir le détail ci-dessous`, 'amber');
        } else if (result.stats.creees > 0) {
          onNotify(`${result.stats.creees} abonnement(s) synchronisé(s) avec Djedje`, 'green');
        } else {
          onNotify('Rien à synchroniser — tout est déjà à jour côté Djedje', 'blue');
        }
      } else {
        onNotify(result.error || 'Échec du rattrapage', 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setRattrapageRunning(false);
    }
  };

  const loadUsers = async () => {
    setLoading(true);
    try {
      const result = await invoke<{ success: boolean; data: StardustUser[]; error?: string }>('list_users', {
        actingUserId: currentUser.id
      });
      if (result.success) {
        setUsers(result.data);
      } else {
        onNotify(result.error || 'Erreur de chargement des utilisateurs', 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadUsers();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const toggleStatus = async (target: StardustUser) => {
    const nextStatus = target.status === 'active' ? 'suspended' : 'active';
    setBusyUserId(target.id);
    try {
      const result = await invoke<{ success: boolean; error?: string }>('set_user_status', {
        request: { acting_user_id: currentUser.id, target_user_id: target.id, status: nextStatus }
      });
      if (result.success) {
        onNotify(nextStatus === 'suspended' ? `${target.name} a été bloqué` : `${target.name} a été débloqué`, nextStatus === 'suspended' ? 'amber' : 'green');
        loadUsers();
      } else {
        onNotify(result.error || 'Échec de la mise à jour', 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setBusyUserId(null);
    }
  };

  const resetPassword = async (target: StardustUser) => {
    setBusyUserId(target.id);
    try {
      const result = await invoke<{ success: boolean; error?: string; temp_password?: string }>('reset_user_password', {
        request: { acting_user_id: currentUser.id, target_user_id: target.id }
      });
      if (result.success && result.temp_password) {
        setTempPasswordInfo({ email: target.email, password: result.temp_password });
        loadUsers();
      } else {
        onNotify(result.error || 'Échec de la réinitialisation', 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setBusyUserId(null);
    }
  };

  const changeRole = async (target: StardustUser, role: StardustUser['role']) => {
    setBusyUserId(target.id);
    try {
      const result = await invoke<{ success: boolean; error?: string }>('update_user_role', {
        request: { acting_user_id: currentUser.id, target_user_id: target.id, role }
      });
      if (result.success) {
        onNotify(`Rôle de ${target.name} mis à jour`, 'green');
        loadUsers();
      } else {
        onNotify(result.error || 'Échec de la mise à jour du rôle', 'red');
      }
    } catch (error) {
      onNotify(`Erreur: ${error}`, 'red');
    } finally {
      setBusyUserId(null);
    }
  };

  return (
    <div className="text-[#e6edf3]">
      <div className="flex items-center justify-between py-4 pb-5 border-b border-[#21262d] mb-6">
        <div className="flex items-center gap-3">
          <div className="w-8 h-8 bg-[rgba(56,139,253,0.08)] border border-[rgba(56,139,253,0.25)] flex items-center justify-center text-[#388bfd]">
            <FiShield size={16} />
          </div>
          <div>
            <div className="text-lg font-semibold tracking-[-0.4px]">Administration des comptes</div>
            <div className="text-xs text-[#484f58] font-mono mt-0.5">{users.length} compte(s) Stardust</div>
          </div>
        </div>
        <button
          onClick={() => setShowCreate(true)}
          className="inline-flex items-center gap-1.5 h-9 px-3.5 text-xs font-medium cursor-pointer bg-[#388bfd] text-white hover:bg-[#58a6ff]"
        >
          <FiUserPlus size={14} /> Nouvel utilisateur
        </button>
      </div>

      {/* Synchronisation Djedje */}
      <div className="bg-[#0d1117] border border-[#21262d] p-4 mb-6">
        <div className="flex items-center justify-between flex-wrap gap-3">
          <div className="flex items-start gap-3">
            <div className="w-8 h-8 bg-[rgba(227,179,65,0.08)] border border-[rgba(227,179,65,0.25)] flex items-center justify-center text-[#e3b341] flex-shrink-0">
              <FiCloud size={16} />
            </div>
            <div>
              <div className="text-[13px] font-semibold text-[#e6edf3]">Synchronisation des abonnements Djedje</div>
              <p className="text-[11px] text-[#484f58] mt-0.5 max-w-md">
                Recrée côté Djedje les abonnements manquants pour des licences déjà actives localement
                (ex : échec de synchronisation lors de la création, établissement en doublon). Sans effet sur ce qui est déjà à jour.
              </p>
            </div>
          </div>
          <button
            onClick={runRattrapage}
            disabled={rattrapageRunning}
            className="inline-flex items-center gap-1.5 h-9 px-3.5 text-xs font-medium cursor-pointer border border-[#21262d] text-[#e6edf3] hover:border-[#e3b341] hover:text-[#e3b341] disabled:opacity-50 flex-shrink-0"
          >
            <FiReset size={13} className={rattrapageRunning ? 'animate-spin' : ''} />
            {rattrapageRunning ? 'Synchronisation...' : 'Rattraper les abonnements manquants'}
          </button>
        </div>

        {rattrapageStats && (
          <div className="flex flex-wrap gap-4 mt-4 pt-4 border-t border-[#161b22] text-[12px]">
            <span className="text-[#8b949e]">Examinées: <strong className="text-[#e6edf3]">{rattrapageStats.examinees}</strong></span>
            <span className="text-[#39d353]">Créées: <strong>{rattrapageStats.creees}</strong></span>
            <span className="text-[#8b949e]">Déjà à jour: <strong className="text-[#e6edf3]">{rattrapageStats.deja_existantes}</strong></span>
            <span className="text-[#484f58]">Ignorées: <strong>{rattrapageStats.ignorees}</strong></span>
            {rattrapageStats.erreurs > 0 && (
              <span className="text-[#f85149] flex items-center gap-1">
                <FiAlertTriangle size={12} /> Erreurs: <strong>{rattrapageStats.erreurs}</strong> — voir les logs de l'application pour le détail
              </span>
            )}
          </div>
        )}
      </div>

      {loading ? (
        <div className="text-center py-14 text-[#484f58]">Chargement...</div>
      ) : (
        <div className="bg-[#0d1117] border border-[#21262d]">
          <table className="w-full text-[13px]">
            <thead>
              <tr className="border-b border-[#21262d] text-left text-[11px] uppercase tracking-[0.6px] text-[#484f58]">
                <th className="p-3 font-medium">Utilisateur</th>
                <th className="p-3 font-medium">Rôle</th>
                <th className="p-3 font-medium">Statut</th>
                <th className="p-3 font-medium">Dernière connexion</th>
                <th className="p-3 font-medium text-right">Actions</th>
              </tr>
            </thead>
            <tbody>
              {users.map(u => (
                <tr key={u.id} className="border-b border-[#161b22] last:border-b-0 hover:bg-[#0f1520]">
                  <td className="p-3">
                    <div className="flex items-center gap-2.5">
                      <div className="w-8 h-8 bg-[#1c2330] border border-[#21262d] flex items-center justify-center text-[#388bfd] font-semibold text-xs flex-shrink-0">
                        {u.name.charAt(0).toUpperCase()}
                      </div>
                      <div className="min-w-0">
                        <div className="font-medium text-[#e6edf3] flex items-center gap-1.5">
                          {u.name}
                          {u.is_immutable === 1 && (
                            <span title="Compte superadmin protégé"><FiShield size={11} className="text-[#388bfd]" /></span>
                          )}
                        </div>
                        <div className="text-[11px] text-[#484f58] flex items-center gap-1">
                          <FiMail size={10} /> {u.email}
                        </div>
                      </div>
                    </div>
                  </td>
                  <td className="p-3">
                    {u.is_immutable === 1 ? (
                      <span className={`inline-flex px-2 py-0.5 text-[11px] font-medium border ${ROLE_META[u.role].color}`}>
                        {ROLE_META[u.role].label}
                      </span>
                    ) : (
                      <select
                        value={u.role}
                        disabled={busyUserId === u.id}
                        onChange={e => changeRole(u, e.target.value as StardustUser['role'])}
                        className="h-8 px-2 bg-[#161b22] border border-[#21262d] text-[#e6edf3] text-[11px] focus:border-[#388bfd] focus:outline-none"
                      >
                        <option value="admin">Admin</option>
                        <option value="receptionniste">Réceptionniste</option>
                        <option value="superadmin">Super Admin</option>
                      </select>
                    )}
                    {u.must_change_password === 1 && (
                      <div className="text-[10px] text-[#e3b341] mt-1 flex items-center gap-1">
                        <FiClock size={10} /> Réinitialisation requise
                      </div>
                    )}
                  </td>
                  <td className="p-3">
                    <span className={`inline-flex items-center gap-1 px-2 py-0.5 text-[11px] font-medium border ${
                      u.status === 'active'
                        ? 'text-[#39d353] border-[#39d353]/40 bg-[#39d353]/10'
                        : 'text-[#f85149] border-[#f85149]/40 bg-[#f85149]/10'
                    }`}>
                      {u.status === 'active' ? 'Actif' : 'Bloqué'}
                    </span>
                  </td>
                  <td className="p-3 text-[#8b949e] text-[12px]">
                    {u.last_login ? new Date(u.last_login).toLocaleString('fr-FR') : 'Jamais connecté'}
                  </td>
                  <td className="p-3">
                    <div className="flex items-center justify-end gap-1.5">
                      <button
                        onClick={() => resetPassword(u)}
                        disabled={busyUserId === u.id}
                        title="Réinitialiser le mot de passe"
                        className="w-8 h-8 flex items-center justify-center border border-[#21262d] text-[#8b949e] hover:text-[#388bfd] hover:border-[#388bfd] disabled:opacity-50"
                      >
                        <FiReset size={13} />
                      </button>
                      {u.is_immutable === 1 ? (
                        <span className="w-8 h-8 flex items-center justify-center text-[#30363d]" title="Compte protégé">
                          <FiLock size={13} />
                        </span>
                      ) : (
                        <button
                          onClick={() => toggleStatus(u)}
                          disabled={busyUserId === u.id}
                          title={u.status === 'active' ? 'Bloquer' : 'Débloquer'}
                          className={`w-8 h-8 flex items-center justify-center border disabled:opacity-50 ${
                            u.status === 'active'
                              ? 'border-[#21262d] text-[#8b949e] hover:text-[#f85149] hover:border-[#f85149]'
                              : 'border-[#21262d] text-[#8b949e] hover:text-[#39d353] hover:border-[#39d353]'
                          }`}
                        >
                          {u.status === 'active' ? <FiLock size={13} /> : <FiUnlock size={13} />}
                        </button>
                      )}
                    </div>
                  </td>
                </tr>
              ))}
              {users.length === 0 && (
                <tr>
                  <td colSpan={5} className="p-10 text-center text-[#484f58]">
                    <FiUsers size={28} className="mx-auto mb-2 opacity-50" />
                    Aucun utilisateur
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      )}

      {showCreate && (
        <CreateUserModal
          actingUserId={currentUser.id}
          onClose={() => setShowCreate(false)}
          onCreated={(email, password) => { setTempPasswordInfo({ email, password }); loadUsers(); }}
          onNotify={onNotify}
        />
      )}

      {tempPasswordInfo && (
        <TempPasswordModal
          email={tempPasswordInfo.email}
          password={tempPasswordInfo.password}
          onClose={() => setTempPasswordInfo(null)}
        />
      )}
    </div>
  );
}
