import { useEffect, useRef, useState } from 'react';
import type { ElementType } from 'react';
import {
  FiCheckCircle,
  FiAlertCircle,
  FiInfo,
  FiXCircle,
  FiX,
  FiBell
} from 'react-icons/fi';

export interface ToastProps {
  message: string;
  type: 'green' | 'red' | 'amber' | 'blue';
  duration?: number;
  onClose?: () => void;
  position?: 'top-right' | 'top-left' | 'bottom-right' | 'bottom-left' | 'top-center' | 'bottom-center';
  showIcon?: boolean;
  showCloseButton?: boolean;
  /** @deprecated la barre de progression a été retirée ; la prop est ignorée */
  progress?: boolean;
}

// Charte noir & blanc : le type n'est plus porté par une couleur mais par
// l'icône et un petit libellé, comme le reste de l'interface.
const TYPES: Record<ToastProps['type'], { icon: ElementType; label: string; urgent: boolean }> = {
  green: { icon: FiCheckCircle, label: 'Succès', urgent: false },
  red: { icon: FiXCircle, label: 'Erreur', urgent: true },
  amber: { icon: FiAlertCircle, label: 'Attention', urgent: true },
  blue: { icon: FiInfo, label: 'Information', urgent: false },
};

const FONT = "'DM Sans', ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif";

// ✨ Poussière d'étoile : même ciel que la pastille de l'onglet actif.
const STARS: { x: number; y: number; s: number; d: number; t: number }[] = [
  { x: 4,  y: 28, s: 1.5, d: 3.2, t: 0 },
  { x: 10, y: 74, s: 1,   d: 2.6, t: 0.8 },
  { x: 17, y: 16, s: 1,   d: 3.8, t: 1.5 },
  { x: 24, y: 58, s: 2,   d: 4.2, t: 0.3 },
  { x: 31, y: 30, s: 1,   d: 2.9, t: 2.1 },
  { x: 38, y: 84, s: 1.5, d: 3.5, t: 1.1 },
  { x: 45, y: 12, s: 1,   d: 3.1, t: 0.5 },
  { x: 52, y: 52, s: 1.5, d: 4.4, t: 1.8 },
  { x: 59, y: 24, s: 2,   d: 3.6, t: 2.6 },
  { x: 66, y: 70, s: 1,   d: 2.7, t: 0.2 },
  { x: 73, y: 38, s: 1.5, d: 3.9, t: 1.3 },
  { x: 80, y: 14, s: 1,   d: 3.3, t: 2.4 },
  { x: 86, y: 62, s: 2,   d: 4.1, t: 0.9 },
  { x: 92, y: 34, s: 1,   d: 2.8, t: 1.7 },
  { x: 96, y: 80, s: 1,   d: 3.0, t: 0.6 },
  { x: 48, y: 90, s: 1,   d: 3.4, t: 2.9 },
];

export default function Toast({
  message,
  type,
  duration = 3000,
  onClose,
  position = 'bottom-right',
  showIcon = true,
  showCloseButton = true
}: ToastProps) {
  const [isVisible, setIsVisible] = useState(true);
  const [isExiting, setIsExiting] = useState(false);
  const closing = useRef(false);

  const handleClose = () => {
    if (closing.current) return;
    closing.current = true;
    setIsExiting(true);
    setTimeout(() => {
      setIsVisible(false);
      onClose?.();
    }, 300);
  };

  useEffect(() => {
    const timer = setTimeout(handleClose, duration);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [duration]);

  if (!isVisible) return null;

  const cfg = TYPES[type] ?? { icon: FiBell, label: 'Notification', urgent: false };
  const Icon = cfg.icon;

  const isLeft = position.endsWith('left');
  const isCenter = position.endsWith('center');
  const isTop = position.startsWith('top');

  // Le conteneur fixe porte la position ; seule la carte intérieure s'anime
  // (une animation de transform écraserait sinon le centrage).
  const place = `${isTop ? 'top-6' : 'bottom-6'} ${
    isCenter ? 'left-1/2 -translate-x-1/2' : isLeft ? 'left-6' : 'right-6'
  } max-[480px]:left-4 max-[480px]:right-4 max-[480px]:translate-x-0`;

  const motion = isCenter ? (isTop ? 'Down' : 'Up') : isLeft ? 'Left' : 'Right';
  const anim = isExiting
    ? `animate-[tsOut${motion}_0.3s_cubic-bezier(0.4,0,0.2,1)_forwards]`
    : `animate-[tsIn${motion}_0.45s_cubic-bezier(0.22,1,0.36,1)_both]`;

  return (
    <>
      <style>{`
        @keyframes tsInRight { from { opacity: 0; transform: translateX(24px) scale(0.98); } to { opacity: 1; transform: none; } }
        @keyframes tsOutRight { from { opacity: 1; transform: none; } to { opacity: 0; transform: translateX(24px); } }
        @keyframes tsInLeft { from { opacity: 0; transform: translateX(-24px) scale(0.98); } to { opacity: 1; transform: none; } }
        @keyframes tsOutLeft { from { opacity: 1; transform: none; } to { opacity: 0; transform: translateX(-24px); } }
        @keyframes tsInUp { from { opacity: 0; transform: translateY(20px) scale(0.98); } to { opacity: 1; transform: none; } }
        @keyframes tsOutUp { from { opacity: 1; transform: none; } to { opacity: 0; transform: translateY(-20px); } }
        @keyframes tsInDown { from { opacity: 0; transform: translateY(-20px) scale(0.98); } to { opacity: 1; transform: none; } }
        @keyframes tsOutDown { from { opacity: 1; transform: none; } to { opacity: 0; transform: translateY(20px); } }
        @keyframes tsTwinkle {
          0%, 100% { opacity: 0.12; transform: scale(0.7); }
          50%      { opacity: 1;    transform: scale(1.3); }
        }
        @keyframes tsIcon { 0% { transform: scale(0.6); opacity: 0; } 60% { transform: scale(1.1); } 100% { transform: scale(1); opacity: 1; } }
        @media (prefers-reduced-motion: reduce) {
          .ts-card, .ts-star, .ts-icon { animation: none !important; }
        }
      `}</style>

      <div className={`fixed z-[9999] w-[360px] max-w-[calc(100vw-32px)] ${place}`} style={{ fontFamily: FONT }}>
        <div
          role={cfg.urgent ? 'alert' : 'status'}
          aria-live={cfg.urgent ? 'assertive' : 'polite'}
          className={`ts-card relative overflow-hidden rounded-[14px] border border-[#2A2A2A] shadow-[0_18px_40px_-14px_rgba(0,0,0,0.5),inset_0_1px_0_rgba(255,255,255,0.07)] ${anim}`}
          style={{ background: 'linear-gradient(180deg, #181818 0%, #0A0A0A 100%)' }}
        >
          {/* Ciel étoilé */}
          <div className="pointer-events-none absolute inset-0" aria-hidden="true">
            {STARS.map((st, i) => (
              <span
                key={i}
                className="ts-star absolute rounded-full bg-white"
                style={{
                  left: `${st.x}%`,
                  top: `${st.y}%`,
                  width: st.s,
                  height: st.s,
                  boxShadow: st.s >= 2 ? '0 0 4px 1px rgba(255,255,255,0.7)' : undefined,
                  animation: `tsTwinkle ${st.d}s ease-in-out ${st.t}s infinite`,
                }}
              />
            ))}
          </div>

          <div className="relative flex items-start gap-3 p-4">
            {showIcon && (
              <span
                className="ts-icon flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] border border-white/15 bg-white/[0.06] text-white"
                style={{ animation: 'tsIcon 0.4s cubic-bezier(0.22,1,0.36,1) both' }}
              >
                <Icon size={18} />
              </span>
            )}

            <div className="min-w-0 flex-1 pt-0.5">
              <div className="mb-0.5 flex items-center gap-2 text-[11px] font-medium text-white/50">
                <span>{cfg.label}</span>
                <span className="h-[3px] w-[3px] rounded-full bg-white/30" />
                <span>À l'instant</span>
              </div>
              <div className="text-[13.5px] font-medium leading-snug text-white">{message}</div>
            </div>

            {showCloseButton && (
              <button
                type="button"
                className="flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-lg border-none bg-transparent text-white/50 transition-colors duration-200 hover:bg-white/10 hover:text-white"
                onClick={handleClose}
                aria-label="Fermer"
              >
                <FiX size={15} />
              </button>
            )}
          </div>
        </div>
      </div>
    </>
  );
}

// Composant Toast Container pour gérer plusieurs toasts
export function ToastContainer({ toasts, onClose }: {
  toasts: Array<{ id: string } & ToastProps>;
  onClose: (id: string) => void;
}) {
  return (
    <>
      {toasts.map(toast => (
        <Toast
          key={toast.id}
          {...toast}
          onClose={() => onClose(toast.id)}
        />
      ))}
    </>
  );
}

// Hook personnalisé pour gérer les toasts
export function useToast() {
  const [toasts, setToasts] = useState<Array<{ id: string } & ToastProps>>([]);

  const showToast = (
    message: string,
    type: ToastProps['type'] = 'blue',
    options?: Partial<Omit<ToastProps, 'message' | 'type'>>
  ) => {
    const id = Math.random().toString(36).substring(2, 9);
    const toast = {
      id,
      message,
      type,
      ...options
    };

    setToasts(prev => [...prev, toast]);

    setTimeout(() => {
      removeToast(id);
    }, (options?.duration || 3000) + 350);

    return id;
  };

  const removeToast = (id: string) => {
    setToasts(prev => prev.filter(toast => toast.id !== id));
  };

  const success = (message: string, options?: Partial<ToastProps>) =>
    showToast(message, 'green', options);

  const error = (message: string, options?: Partial<ToastProps>) =>
    showToast(message, 'red', options);

  const warning = (message: string, options?: Partial<ToastProps>) =>
    showToast(message, 'amber', options);

  const info = (message: string, options?: Partial<ToastProps>) =>
    showToast(message, 'blue', options);

  return {
    toasts,
    showToast,
    removeToast,
    success,
    error,
    warning,
    info,
    ToastContainer: () => (
      <ToastContainer toasts={toasts} onClose={removeToast} />
    )
  };
}