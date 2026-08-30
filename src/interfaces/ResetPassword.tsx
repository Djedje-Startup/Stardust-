import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AuthUser } from "./Connexion";

interface ResetPasswordProps {
  user: AuthUser;
  currentPassword: string;
  onDone: (user: AuthUser) => void;
  onCancel: () => void;
}

export default function ResetPassword({ user, currentPassword, onDone, onCancel }: ResetPasswordProps) {
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setError("");

    if (newPassword.length < 8) {
      setError("Le mot de passe doit contenir au moins 8 caractères.");
      return;
    }
    if (newPassword !== confirmPassword) {
      setError("Les deux mots de passe ne correspondent pas.");
      return;
    }
    if (newPassword === currentPassword) {
      setError("Le nouveau mot de passe doit être différent du mot de passe temporaire.");
      return;
    }

    setLoading(true);
    try {
      const result = await invoke<{ success: boolean; error?: string }>("change_password", {
        request: {
          user_id: user.id,
          current_password: currentPassword,
          new_password: newPassword,
        },
      });
      if (result.success) {
        onDone({ ...user, must_change_password: false });
      } else {
        setError(result.error || "Échec de la réinitialisation.");
      }
    } catch (err) {
      setError(`Erreur: ${err}`);
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="min-h-screen w-full flex items-center justify-center font-['IBM_Plex_Sans'] bg-[#090c10] text-[#e6edf3] antialiased fixed inset-0">
      <div className="w-full max-w-[400px] bg-[#0d1117] border border-[#21262d] p-8 mx-4">
        <div className="mb-6">
          <div className="font-['IBM_Plex_Mono'] text-[10px] font-medium tracking-[2px] uppercase text-[#388bfd] mb-2.5">
            Première connexion
          </div>
          <h1 className="font-['Syne'] text-[24px] font-bold tracking-[-0.5px] text-[#e6edf3] leading-none mb-2">
            Choisissez un mot de passe
          </h1>
          <p className="text-[13px] text-[#8b949e] font-light leading-relaxed">
            Pour la sécurité de votre compte ({user.email}), vous devez définir un
            nouveau mot de passe avant de continuer.
          </p>
        </div>

        <form onSubmit={handleSubmit} className="flex flex-col gap-4" noValidate>
          <div className="flex flex-col gap-2">
            <label className="text-[11px] font-semibold tracking-[0.8px] uppercase text-[#484f58]">
              Nouveau mot de passe
            </label>
            <input
              type="password"
              autoComplete="new-password"
              value={newPassword}
              onChange={(e) => { setNewPassword(e.target.value); setError(""); }}
              className="w-full h-11 px-3.5 bg-[#090c10] border border-[#21262d] outline-none text-[13px] text-[#e6edf3] font-['IBM_Plex_Mono'] focus:border-[#388bfd]"
              placeholder="Au moins 8 caractères"
            />
          </div>

          <div className="flex flex-col gap-2">
            <label className="text-[11px] font-semibold tracking-[0.8px] uppercase text-[#484f58]">
              Confirmer le mot de passe
            </label>
            <input
              type="password"
              autoComplete="new-password"
              value={confirmPassword}
              onChange={(e) => { setConfirmPassword(e.target.value); setError(""); }}
              className="w-full h-11 px-3.5 bg-[#090c10] border border-[#21262d] outline-none text-[13px] text-[#e6edf3] font-['IBM_Plex_Mono'] focus:border-[#388bfd]"
              placeholder="Confirmez le mot de passe"
            />
          </div>

          {error && (
            <div className="text-xs text-[#f85149] bg-[rgba(248,81,73,0.06)] border border-[rgba(248,81,73,0.25)] py-2.5 px-3">
              {error}
            </div>
          )}

          <button
            type="submit"
            disabled={loading}
            className="h-12 bg-[#388bfd] border-none text-white font-['IBM_Plex_Sans'] text-[13px] font-semibold cursor-pointer mt-1 w-full hover:bg-[#58a6ff] disabled:opacity-60"
          >
            {loading ? "Enregistrement..." : "Valider et continuer"}
          </button>

          <button
            type="button"
            onClick={onCancel}
            className="text-xs text-[#484f58] bg-transparent border-none cursor-pointer hover:text-[#8b949e]"
          >
            Se déconnecter
          </button>
        </form>
      </div>
    </div>
  );
}
