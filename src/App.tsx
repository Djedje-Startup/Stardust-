import React, { useState, useEffect } from "react";
import { BrowserRouter as Router, Routes, Route, Navigate } from "react-router-dom";
import Accueil        from "./interfaces/Accueil";
import Login, { AuthUser } from "./interfaces/Connexion";
import ResetPassword   from "./interfaces/ResetPassword";
import SplashScreen    from "./components/splashscreen";

const SPLASH_FALLBACK_MS = 4000;
const SESSION_KEY = "stardust-auth-user";

const App: React.FC = () => {
  const [loading,  setLoading]  = useState(true);
  const [fadeOut,  setFadeOut]  = useState(false);
  const [user,     setUser]     = useState<AuthUser | null>(null);
  // ✅ Gardé en mémoire (jamais persisté) uniquement pour la réinitialisation
  // obligatoire du mot de passe à la première connexion — évite de
  // redemander le mot de passe temporaire que l'utilisateur vient de saisir.
  const [pendingPassword, setPendingPassword] = useState<string>("");

  useEffect(() => {
    const stored = sessionStorage.getItem(SESSION_KEY);
    if (stored) {
      try {
        const parsed: AuthUser = JSON.parse(stored);
        if (!parsed.must_change_password) setUser(parsed);
      } catch {
        sessionStorage.removeItem(SESSION_KEY);
      }
    }

    const fallback = setTimeout(() => dismissSplash(), SPLASH_FALLBACK_MS);
    return () => clearTimeout(fallback);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function dismissSplash() {
    setFadeOut(true);
    setTimeout(() => setLoading(false), 300);
  }

  const handleLogin = (loggedInUser: AuthUser, passwordUsed: string) => {
    if (loggedInUser.must_change_password) {
      // ✅ Ne pas persister/authentifier tant que le mot de passe temporaire
      // n'a pas été changé — évite de laisser entrer dans l'app un compte
      // dont le mot de passe est encore celui communiqué par le superadmin.
      setPendingPassword(passwordUsed);
      setUser(loggedInUser);
      return;
    }
    setUser(loggedInUser);
    sessionStorage.setItem(SESSION_KEY, JSON.stringify(loggedInUser));
  };

  const handlePasswordResetDone = (updatedUser: AuthUser) => {
    setPendingPassword("");
    setUser(updatedUser);
    sessionStorage.setItem(SESSION_KEY, JSON.stringify(updatedUser));
  };

  const handleLogout = () => {
    setUser(null);
    setPendingPassword("");
    sessionStorage.removeItem(SESSION_KEY);
  };

  // ── Splash ────────────────────────────────────────────────────────────────
  if (loading) {
    return (
      <div style={{ transition: "opacity 0.3s" }} className={fadeOut ? "opacity-0" : "opacity-100"}>
        <SplashScreen onFinish={dismissSplash} />
      </div>
    );
  }

  const isAuthenticated = !!user && !user.must_change_password;
  const needsPasswordReset = !!user && user.must_change_password;

  // ── Réinitialisation obligatoire du mot de passe (première connexion) ──────
  if (needsPasswordReset && user) {
    return (
      <ResetPassword
        user={user}
        currentPassword={pendingPassword}
        onDone={handlePasswordResetDone}
        onCancel={handleLogout}
      />
    );
  }

  // ── App ───────────────────────────────────────────────────────────────────
  return (
    <Router>
      <Routes>
        <Route
          path="/login"
          element={isAuthenticated ? <Navigate to="/Accueil" replace /> : <Login onLogin={handleLogin} />}
        />
        <Route
          path="/Accueil"
          element={isAuthenticated && user ? <Accueil user={user} onLogout={handleLogout} /> : <Navigate to="/login" replace />}
        />
        <Route
          path="/"
          element={isAuthenticated ? <Navigate to="/Accueil" replace /> : <Navigate to="/login" replace />}
        />
        <Route
          path="*"
          element={isAuthenticated ? <Navigate to="/Accueil" replace /> : <Navigate to="/login" replace />}
        />
      </Routes>
    </Router>
  );
};

export default App;
