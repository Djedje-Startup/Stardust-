import { useState, useEffect, useRef, useLayoutEffect, useCallback } from 'react';
import type { ElementType } from 'react';
import {
  FiKey, FiCreditCard, FiSettings, FiLogOut, FiBell, FiSearch,
  FiMenu, FiChevronLeft, FiChevronRight, FiUsers, FiTag,
  FiHome, FiDollarSign
} from 'react-icons/fi';
import KeysPage          from '../components/CleActvation';
import SubscriptionsPage from '../components/Abonnement';
import OffresPage        from '../components/Offres';
import EtablissementsPage from '../components/Etablissements';
import CaissePage        from '../components/Caisse';
import Dashboard         from '../components/Dashboard';
import Toast             from '../components/Toast';
import AdminPanel        from '../components/AdminPanel';
import type { AuthUser } from './Connexion';

interface NavItem {
  id: string;
  icon: ElementType;
  label: string;
  badge?: string;
  badgeColor?: 'green' | 'amber' | 'red';
}

interface ToastMessage {
  msg: string;
  type: 'green' | 'red' | 'amber' | 'blue';
}

type NotificationType = 'green' | 'red' | 'amber' | 'blue';

interface AccueilProps {
  user: AuthUser;
  onLogout?: () => void;
}

// ✅ Pages accessibles par rôle. 'settings' (interface d'administration des
// comptes) n'existe que pour le superadmin. Le/la réceptionniste n'a que le
// dashboard (lecture) + les abonnements (uniquement pour y réactiver un
// abonnement — la page elle-même masque déjà les autres actions selon le
// rôle, voir Abonnement.tsx).
const PAGES_BY_ROLE: Record<AuthUser['role'], string[]> = {
  superadmin: ['dashboard', 'etablissements', 'keys', 'subscriptions', 'offres', 'caisse', 'settings'],
  admin: ['dashboard', 'etablissements', 'keys', 'subscriptions', 'offres'],
  receptionniste: ['dashboard', 'subscriptions'],
};

const ROLE_LABELS: Record<AuthUser['role'], string> = {
  superadmin: 'Super Admin',
  admin: 'Administrateur',
  receptionniste: 'Réceptionniste',
};

// Police sans-serif avec repli système : plus jamais de serif si DM Sans ne charge pas.
const FONT = "'DM Sans', ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif";

// ✨ Stardust = « poussière d'étoile » : le fond de l'onglet actif est un
// ciel étoilé, comme le plafond d'une Rolls-Royce (Starlight Headliner).
// Positions en % pour s'adapter à la largeur (barre étendue ou réduite).
const STARS: { x: number; y: number; s: number; d: number; t: number }[] = [
  { x: 6,  y: 30, s: 1.5, d: 3.2, t: 0 },
  { x: 12, y: 70, s: 1,   d: 2.6, t: 0.8 },
  { x: 19, y: 18, s: 1,   d: 3.8, t: 1.5 },
  { x: 27, y: 62, s: 2,   d: 4.2, t: 0.3 },
  { x: 34, y: 34, s: 1,   d: 2.9, t: 2.1 },
  { x: 42, y: 80, s: 1.5, d: 3.5, t: 1.1 },
  { x: 49, y: 14, s: 1,   d: 3.1, t: 0.5 },
  { x: 56, y: 56, s: 1.5, d: 4.4, t: 1.8 },
  { x: 63, y: 26, s: 2,   d: 3.6, t: 2.6 },
  { x: 70, y: 72, s: 1,   d: 2.7, t: 0.2 },
  { x: 77, y: 40, s: 1.5, d: 3.9, t: 1.3 },
  { x: 84, y: 16, s: 1,   d: 3.3, t: 2.4 },
  { x: 90, y: 64, s: 2,   d: 4.1, t: 0.9 },
  { x: 95, y: 36, s: 1,   d: 2.8, t: 1.7 },
  { x: 38, y: 50, s: 1,   d: 3.4, t: 2.9 },
  { x: 74, y: 88, s: 1,   d: 3.0, t: 0.6 },
];

const navBtn = (active: boolean, collapsed: boolean) =>
  `group relative z-[1] mb-1 flex w-full cursor-pointer items-center gap-3 whitespace-nowrap rounded-[10px] border-none py-2.5 text-left text-[13.5px] font-medium transition-colors duration-300 ${
    collapsed ? 'justify-center px-0' : 'px-3'
  } ${active ? 'bg-transparent text-white' : 'bg-transparent text-[#52525B] hover:bg-[#F4F4F5] hover:text-[#111]'}`;

const sectionLabel = (collapsed: boolean) =>
  `mb-2 whitespace-nowrap text-[10px] font-semibold uppercase tracking-[0.16em] text-[#A1A1AA] ${collapsed ? 'px-0 text-center' : 'px-3'}`;

export default function Accueil({ user, onLogout }: AccueilProps) {
  const allowedPages = PAGES_BY_ROLE[user.role];
  const [currentPage, setCurrentPage] = useState<string>('dashboard');
  const [navOpen, setNavOpen] = useState<boolean>(false);
  const [navCollapsed, setNavCollapsed] = useState<boolean>(false);
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const [isMobile, setIsMobile] = useState<boolean>(window.innerWidth <= 768);
  const [profileOpen, setProfileOpen] = useState<boolean>(false);

  const userBtnRef = useRef<HTMLButtonElement>(null);

  // ✨ Pastille d'onglet actif : un seul élément noir étoilé qui glisse d'un onglet à l'autre
  const navRef = useRef<HTMLElement>(null);
  const itemRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const [pill, setPill] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const [pillReady, setPillReady] = useState<boolean>(false); // évite l'animation au tout premier affichage

  useEffect(() => {
    const handleResize = () => {
      const mobile = window.innerWidth <= 768;
      setIsMobile(mobile);
      if (!mobile && navOpen) {
        setNavOpen(false);
      }
    };

    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
  }, [navOpen]);

  const showNotification = (msg: string, type: NotificationType = 'green') => {
    setToast({ msg, type });
    setTimeout(() => setToast(null), 3000);
  };

  const handleLogout = () => {
    onLogout?.();
  };

  const allNavItems: NavItem[] = [
    { id: 'dashboard', icon: FiHome, label: 'Dashboard', badge: '5', badgeColor: 'amber' },
    { id: 'etablissements', icon: FiUsers, label: 'Établissements', badge: '12', badgeColor: 'green' },
    { id: 'keys', icon: FiKey, label: "Clés d'activation", badge: '5' },
    { id: 'subscriptions', icon: FiCreditCard, label: 'Abonnements', badge: '1', badgeColor: 'amber' },
    { id: 'offres', icon: FiTag, label: 'Offres', badge: '8', badgeColor: 'green' },
    { id: 'caisse', icon: FiDollarSign, label: 'Caisse' },
  ];
  const navItems: NavItem[] = allNavItems.filter(item => allowedPages.includes(item.id));

  const pageTitles: Record<string, string> = {
    dashboard: 'Dashboard',
    etablissements: 'Établissements',
    keys: "Clés d'activation",
    subscriptions: 'Abonnements',
    offres: 'Gestion des Offres',
    caisse: 'Caisse',
    settings: 'Administration',
  };

  const navigateTo = (pageId: string) => {
    if (!allowedPages.includes(pageId)) return;
    setCurrentPage(pageId);
    if (isMobile) {
      setNavOpen(false);
    }
  };

  const toggleNavCollapse = () => {
    if (!isMobile) {
      setNavCollapsed(!navCollapsed);
    }
  };

  const renderPage = () => {
    // ✅ Filet de sécurité : si l'onglet courant n'est plus autorisé pour ce
    // rôle (ex: session restaurée après un changement de rôle), on retombe
    // sur le dashboard plutôt que d'afficher une page non permise.
    if (!allowedPages.includes(currentPage)) {
      return <Dashboard onNotify={showNotification} />;
    }
    switch (currentPage) {
      case 'dashboard':
        return <Dashboard onNotify={showNotification} />;
      case 'etablissements':
        return <EtablissementsPage onNotify={showNotification} />;
      case 'keys':
        return <KeysPage onNotify={showNotification} />;
      case 'subscriptions':
        return <SubscriptionsPage onNotify={showNotification} role={user.role} />;
      case 'offres':
        return <OffresPage onNotify={showNotification} role={user.role} />;
      case 'caisse':
        return <CaissePage onNotify={showNotification} />;
      case 'settings':
        return <AdminPanel currentUser={user} onNotify={showNotification} />;
      default:
        return <Dashboard onNotify={showNotification} />;
    }
  };

  const slim = navCollapsed && !isMobile; // barre latérale réduite (icônes seules)

  // Mesure la position de l'onglet actif (relative à la barre latérale)
  const measure = useCallback(() => {
    const el = itemRefs.current[currentPage];
    if (!el) { setPill(null); return; }
    setPill({ x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight });
  }, [currentPage]);

  useLayoutEffect(() => {
    measure();
    const id = requestAnimationFrame(() => setPillReady(true));
    return () => cancelAnimationFrame(id);
  }, [measure, slim, isMobile, user.role]);

  // Suit les changements de largeur de la barre (réduction / extension)
  useEffect(() => {
    const nav = navRef.current;
    if (!nav || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => measure());
    ro.observe(nav);
    return () => ro.disconnect();
  }, [measure]);

  return (
    <div className="flex h-screen overflow-hidden bg-[#F4F4F1] text-sm leading-relaxed text-[#111] antialiased" style={{ fontFamily: FONT }}>
      <style>{`
        @import url('https://fonts.googleapis.com/css2?family=DM+Sans:wght@300;400;500;600;700&display=swap');

        button, input, select, textarea { font-family: inherit; }
        ::-webkit-scrollbar { width: 8px; height: 8px; }
        ::-webkit-scrollbar-track { background: transparent; }
        ::-webkit-scrollbar-thumb { background: #D4D4D8; border-radius: 8px; }
        ::-webkit-scrollbar-thumb:hover { background: #A1A1AA; }

        @keyframes fadeIn {
          from { opacity: 0; }
          to { opacity: 1; }
        }
        /* Scintillement des étoiles de l'onglet actif */
        @keyframes sdTwinkle {
          0%, 100% { opacity: 0.12; transform: scale(0.7); }
          50%      { opacity: 1;    transform: scale(1.3); }
        }
        /* Entrée fluide de la page à chaque changement d'onglet */
        @keyframes sdPage {
          from { opacity: 0; transform: translateY(16px) scale(0.995); }
          to   { opacity: 1; transform: translateY(0) scale(1); }
        }
        @keyframes sdTitle {
          from { opacity: 0; transform: translateY(8px); }
          to   { opacity: 1; transform: translateY(0); }
        }
        .sd-page  { animation: sdPage 0.55s cubic-bezier(0.22, 1, 0.36, 1) both; }
        .sd-title { animation: sdTitle 0.45s cubic-bezier(0.22, 1, 0.36, 1) both; }
        @media (prefers-reduced-motion: reduce) {
          .sd-page, .sd-title, .sd-star { animation: none !important; }
          .sd-pill { transition: none !important; }
        }
      `}</style>

      {/* Overlay mobile */}
      {isMobile && (
        <div
          className={`fixed inset-0 z-[99] bg-black/30 animate-[fadeIn_0.2s_ease] ${navOpen ? 'block' : 'hidden'}`}
          onClick={() => setNavOpen(false)}
          aria-hidden="true"
        />
      )}

      {/* Navigation latérale */}
      <nav
        ref={navRef}
        className={`fixed bottom-0 left-0 top-0 z-[100] flex flex-col overflow-y-auto overflow-x-hidden border-r border-[#E7E7E4] bg-white transition-all duration-300 ease-[cubic-bezier(0.4,0,0.2,1)] ${
          navOpen ? 'translate-x-0' : isMobile ? '-translate-x-full' : 'translate-x-0'
        } ${slim ? 'w-[76px]' : 'w-[264px]'}`}
      >
        {/* ✨ Pastille noire étoilée : glisse d'un onglet à l'autre avec un léger rebond */}
        {pill && (
          <span
            aria-hidden="true"
            className={`sd-pill pointer-events-none absolute left-0 top-0 z-0 overflow-hidden rounded-[10px] ${
              pillReady ? 'transition-transform duration-[650ms] ease-[cubic-bezier(0.34,1.25,0.64,1)]' : ''
            }`}
            style={{
              width: pill.w,
              height: pill.h,
              transform: `translate(${pill.x}px, ${pill.y}px)`,
              background: 'linear-gradient(180deg, #181818 0%, #0A0A0A 100%)',
            }}
          >
            {STARS.map((st, i) => (
              <span
                key={i}
                className="sd-star absolute rounded-full bg-white"
                style={{
                  left: `${st.x}%`,
                  top: `${st.y}%`,
                  width: st.s,
                  height: st.s,
                  boxShadow: st.s >= 2 ? '0 0 4px 1px rgba(255,255,255,0.7)' : undefined,
                  animation: `sdTwinkle ${st.d}s ease-in-out ${st.t}s infinite`,
                }}
              />
            ))}
          </span>
        )}

        <div className="relative">
          <div className={`flex min-h-[64px] items-center gap-3 ${slim ? 'justify-center px-0 py-4' : 'px-5 py-4'}`}>
            <img src="/stardustlogo.png" alt="Stardust Logo" className="h-8 w-8 object-contain" />
            {!slim && <span className="whitespace-nowrap text-[17px] font-semibold tracking-[-0.02em]">Stardust</span>}
          </div>

          {!isMobile && (
            <button
              className="absolute right-[-12px] top-1/2 z-10 flex h-6 w-6 -translate-y-1/2 cursor-pointer items-center justify-center rounded-full border border-[#E7E7E4] bg-white text-[#71717A] transition-all duration-200 hover:border-[#111] hover:bg-[#111] hover:text-white"
              onClick={toggleNavCollapse}
              title={navCollapsed ? 'Développer' : 'Réduire'}
              type="button"
            >
              {navCollapsed ? <FiChevronRight size={14} /> : <FiChevronLeft size={14} />}
            </button>
          )}
        </div>

        <div className={`border-t border-[#E7E7E4] ${slim ? 'px-2 py-4' : 'px-3 py-4'}`}>
          <div className={sectionLabel(slim)}>{slim ? '···' : 'Menu'}</div>
          {navItems.map((item) => {
            const active = currentPage === item.id;
            return (
              <button
                key={item.id}
                ref={(el) => { itemRefs.current[item.id] = el; }}
                className={navBtn(active, slim)}
                onClick={() => navigateTo(item.id)}
                type="button"
                title={slim ? item.label : undefined}
              >
                <item.icon
                  size={18}
                  className={`shrink-0 transition-transform duration-300 ${active ? 'scale-110' : 'group-hover:scale-105'}`}
                />
                {!slim && (
                  <>
                    <span className="flex-1 text-left">{item.label}</span>
                    {item.badge && (
                      <span
                        className={`min-w-[22px] rounded-full border px-1.5 py-0.5 text-center text-[10px] font-semibold transition-colors duration-300 ${
                          active ? 'border-[#3A3A3A] bg-[#222] text-white' : 'border-[#E7E7E4] bg-[#F4F4F5] text-[#52525B]'
                        }`}
                      >
                        {item.badge}
                      </span>
                    )}
                  </>
                )}
                {slim && item.badge && (
                  <span className={`absolute right-1.5 top-1.5 h-2 w-2 rounded-full border-2 transition-colors duration-300 ${active ? 'border-[#111] bg-white' : 'border-white bg-[#111]'}`} />
                )}
              </button>
            );
          })}
        </div>

        {user.role === 'superadmin' && (
          <div className={`mt-auto ${slim ? 'px-2 py-4' : 'px-3 py-4'}`}>
            <div className={sectionLabel(slim)}>{slim ? '···' : 'Système'}</div>
            <button
              ref={(el) => { itemRefs.current['settings'] = el; }}
              className={navBtn(currentPage === 'settings', slim)}
              onClick={() => navigateTo('settings')}
              type="button"
              title={slim ? 'Administration' : undefined}
            >
              <FiSettings
                size={18}
                className={`shrink-0 transition-transform duration-300 ${currentPage === 'settings' ? 'scale-110 rotate-45' : 'group-hover:rotate-45'}`}
              />
              {!slim && <span className="flex-1 text-left">Administration</span>}
            </button>
          </div>
        )}

        <div className={`border-t border-[#E7E7E4] p-3 ${user.role !== 'superadmin' ? 'mt-auto' : ''}`}>
          <button
            className={`group flex w-full cursor-pointer items-center gap-3 rounded-[10px] border border-[#E7E7E4] bg-white p-2 transition-colors duration-200 hover:border-[#CFCFCA] ${slim ? 'justify-center' : ''}`}
            type="button"
            onClick={handleLogout}
            title={slim ? 'Se déconnecter' : undefined}
          >
            <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-[#111] text-[13px] font-semibold text-white">
              {user.name.charAt(0).toUpperCase()}
            </span>
            {!slim && (
              <>
                <span className="min-w-0 flex-1 text-left">
                  <span className="block truncate text-[13px] font-semibold text-[#111]">{user.name}</span>
                  <span className="block text-[11px] text-[#71717A]">{ROLE_LABELS[user.role]}</span>
                </span>
                <FiLogOut size={16} className="text-[#A1A1AA] transition-all duration-200 group-hover:translate-x-0.5 group-hover:text-[#111]" />
              </>
            )}
          </button>
        </div>
      </nav>

      {/* Contenu principal */}
      <main
        className={`flex h-screen min-w-0 flex-1 flex-col overflow-hidden transition-all duration-300 ease-[cubic-bezier(0.4,0,0.2,1)] ${
          slim ? 'ml-[76px]' : isMobile ? 'ml-0' : 'ml-[264px]'
        }`}
      >
        {/* Barre supérieure */}
        <header className="z-50 flex h-16 shrink-0 items-center gap-3 border-b border-[#E7E7E4] bg-[#F4F4F1] px-4 sm:gap-4 sm:px-8">
          <button
            className="flex h-9 w-9 cursor-pointer items-center justify-center rounded-[10px] border border-[#E7E7E4] bg-white text-[#52525B] transition-all duration-200 hover:border-[#CFCFCA] hover:text-[#111]"
            onClick={() => (isMobile ? setNavOpen(!navOpen) : toggleNavCollapse())}
            type="button"
            aria-label="Menu"
          >
            <FiMenu size={18} />
          </button>

          <div className="flex min-w-0 flex-1 items-center gap-2 overflow-hidden text-[14px]">
            <span className="hidden text-[#A1A1AA] sm:inline">Stardust</span>
            <span className="hidden text-[#D4D4D8] sm:inline">/</span>
            <h1 key={currentPage} className="sd-title truncate font-semibold tracking-[-0.01em] text-[#111]">{pageTitles[currentPage] || 'Stardust'}</h1>
          </div>

          <div className="hidden w-[260px] items-center gap-2.5 rounded-[10px] border border-[#E7E7E4] bg-white px-3.5 py-2 transition-all duration-200 focus-within:w-[320px] focus-within:border-[#111] md:flex">
            <FiSearch size={15} className="text-[#A1A1AA]" />
            <input
              type="text"
              placeholder="Recherche globale..."
              aria-label="Recherche globale"
              className="w-full border-none bg-transparent text-[13px] text-[#111] outline-none placeholder:text-[#A1A1AA]"
            />
          </div>

          <button
            className="relative flex h-9 w-9 cursor-pointer items-center justify-center rounded-[10px] border border-[#E7E7E4] bg-white text-[#52525B] transition-all duration-200 hover:border-[#CFCFCA] hover:text-[#111]"
            onClick={() => showNotification('Aucune nouvelle notification', 'blue')}
            type="button"
            aria-label="Notifications"
          >
            <FiBell size={17} />
            <span className="absolute right-2 top-2 h-2 w-2 rounded-full border-2 border-white bg-[#111]" />
          </button>

          <button
            ref={userBtnRef}
            className={`flex h-9 w-9 cursor-pointer items-center justify-center rounded-full bg-[#111] text-[13px] font-semibold text-white transition-all duration-200 hover:bg-[#2A2A2A] ${
              profileOpen ? 'ring-2 ring-[#111] ring-offset-2 ring-offset-[#F4F4F1]' : ''
            }`}
            type="button"
            aria-label="Profil"
            aria-expanded={profileOpen}
            onClick={() => setProfileOpen(v => !v)}
          >
            {user.name.charAt(0).toUpperCase()}
          </button>
        </header>

        {/* Zone de contenu : la page entre en douceur à chaque changement d'onglet */}
        <div className="min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8">
          <div key={currentPage} className="sd-page h-full">
            {renderPage()}
          </div>
        </div>
      </main>

      {/* Toast de notification */}
      {toast && <Toast message={toast.msg} type={toast.type} />}
    </div>
  );
}