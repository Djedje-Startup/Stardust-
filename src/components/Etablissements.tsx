// src/components/Etablissements.tsx
//
// Dépendances à installer :
//   npm i leaflet react-leaflet            (react-leaflet@4 pour React 18, @5 pour React 19)
//   npm i -D @types/leaflet
//
import { useState, useEffect, useRef } from 'react';
import type { MouseEvent } from 'react';
import { MapContainer, TileLayer, Marker, Tooltip, ZoomControl, useMap } from 'react-leaflet';
import * as L from 'leaflet';
import 'leaflet/dist/leaflet.css';
import {
  FiSearch, FiRefreshCw, FiTarget, FiEdit2, FiTrash2,
  FiCheckCircle, FiClock, FiPlus, FiMapPin, FiKey, FiX,
} from 'react-icons/fi';
import { invoke } from '@tauri-apps/api/core';

interface Etablissement {
  id_etablissement: string;
  nom: string;
  sigle: string | null;
  type_etablissement: string;
  statut: string;
  pays: string;
  region: string;
  ville: string;
  telephone_principal: string;
  email: string | null;
  date_creation: string;
  synced: number;
  sync_date: string | null;
  // Optionnels : si le backend les renvoie, ils sont utilisés tels quels.
  photo_url?: string | null;
  latitude?: number | null;
  longitude?: number | null;
  abonnement?: {
    plan: string;
    duree: string;
    statut: string;
    date_fin: string;
    offre_nom: string;
  };
  licence_count?: number;
}

interface EtablissementsPageProps {
  onNotify?: (msg: string, type: 'green' | 'red' | 'amber' | 'blue') => void;
}

type Coord = [number, number];

/* ───────────── Statuts (noir & blanc) ───────────── */

const STATUT: Record<string, { label: string; cls: string }> = {
  ACTIF: { label: 'Actif', cls: 'border-[#D4D4D8] bg-white text-[#111]' },
  INACTIF: { label: 'Inactif', cls: 'border-[#E7E7E4] bg-[#F4F4F5] text-[#71717A]' },
  EN_ATTENTE: { label: 'En attente', cls: 'border-[#E7E7E4] bg-[#F4F4F5] text-[#71717A]' },
  SUSPENDU: { label: 'Suspendu', cls: 'border-[#111] bg-[#111] text-white' },
};

function Pill({ statut }: { statut: string }) {
  const c = STATUT[statut] || { label: statut, cls: 'border-[#E7E7E4] bg-[#F4F4F5] text-[#71717A]' };
  return (
    <span className={`inline-flex shrink-0 items-center rounded-full border px-2.5 py-0.5 text-[11px] font-medium ${c.cls}`}>
      {c.label}
    </span>
  );
}

const hash = (s: string) => {
  let x = 0;
  for (const ch of s) x = (x * 31 + ch.charCodeAt(0)) >>> 0;
  return x;
};

const fmtDate = (d: string | null | undefined) => {
  if (!d) return '—';
  const dt = new Date(d);
  return isNaN(dt.getTime()) ? '—' : dt.toLocaleDateString('fr-FR');
};

/* ───────────── Localisation des établissements ─────────────
   Les données n'ont pas de coordonnées : on géocode « ville, région, pays » via
   Nominatim (OpenStreetMap), une seule fois par lieu, puis on garde le résultat
   dans le localStorage. Si le backend fournit latitude/longitude, elles priment. */

const DEFAULT_CENTER: Coord = [-4.78, 11.86];
const CACHE_KEY = 'stardust.geocache.v1';

const hasCoord = (e: Etablissement) =>
  typeof e.latitude === 'number' && isFinite(e.latitude) && typeof e.longitude === 'number' && isFinite(e.longitude);

const placeKey = (e: Etablissement) => [e.ville, e.region, e.pays].filter(Boolean).join(', ');

const loadCache = (): Record<string, Coord | null> => {
  try {
    return JSON.parse(localStorage.getItem(CACHE_KEY) || '{}');
  } catch {
    return {};
  }
};
const saveCache = (c: Record<string, Coord | null>) => {
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(c));
  } catch { /* stockage indisponible : on ignore */ }
};

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

// Villes du Congo connues d'avance : placées instantanément, sans réseau.
const norm = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/[^a-z]/g, '');
const KNOWN_CITIES: Record<string, Coord> = {
  pointenoire: [-4.7692, 11.8664],
  brazzaville: [-4.2634, 15.2429],
  dolisie: [-4.1983, 12.6666],
  nkayi: [-4.1833, 13.2833],
  madingou: [-4.15, 13.55],
  kinkala: [-4.3667, 14.7667],
  sibiti: [-3.6833, 13.35],
  owando: [-0.4833, 15.9],
  oyo: [-1.1333, 15.9833],
  ouesso: [1.6136, 16.0517],
  impfondo: [1.6167, 18.0667],
};
const knownCity = (e: Etablissement): Coord | null => KNOWN_CITIES[norm(e.ville || '')] || null;

async function geocode(q: string): Promise<Coord | null> {
  const r = await fetch(`https://nominatim.openstreetmap.org/search?format=json&limit=1&accept-language=fr&q=${encodeURIComponent(q)}`);
  if (!r.ok) throw new Error('geocode');
  const j = await r.json();
  return j[0] ? [parseFloat(j[0].lat), parseFloat(j[0].lon)] : null;
}

function useCoords(items: Etablissement[]) {
  const [cache, setCache] = useState<Record<string, Coord | null>>(loadCache);
  const cacheRef = useRef(cache);
  cacheRef.current = cache;
  const [pending, setPending] = useState(false);

  const placesKey = Array.from(new Set(items.filter((e) => !hasCoord(e) && placeKey(e) && !knownCity(e)).map(placeKey))).join('||');

  useEffect(() => {
    const todo = (placesKey ? placesKey.split('||') : []).filter((p) => !(p in cacheRef.current));
    if (!todo.length) return;
    let cancelled = false;
    (async () => {
      setPending(true);
      try {
        for (const p of todo) {
          if (cancelled) return;
          let c = await geocode(p);
          const parts = p.split(', ');
          if (!c && parts.length > 2) {
            await sleep(1100);
            c = await geocode(`${parts[0]}, ${parts[parts.length - 1]}`);
          }
          const next = { ...cacheRef.current, [p]: c };
          cacheRef.current = next;
          saveCache(next);
          setCache(next);
          await sleep(1100); // limite Nominatim : 1 requête / seconde
        }
      } catch {
        /* hors ligne ou service indisponible : on réessaiera au prochain chargement */
      } finally {
        if (!cancelled) setPending(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [placesKey]);

  const coordOf = (e: Etablissement): Coord | null => {
    if (hasCoord(e)) return [e.latitude as number, e.longitude as number];
    const c = knownCity(e) || cache[placeKey(e)];
    if (!c) return null;
    // léger décalage pour que deux établissements d'une même ville ne se superposent pas
    const h = hash(e.id_etablissement);
    return [c[0] + ((h % 1000) / 1000 - 0.5) * 0.014, c[1] + (((h >> 10) % 1000) / 1000 - 0.5) * 0.014];
  };

  return { coordOf, pending };
}

/* ───────────── Visuel : photo ou filigrane ───────────── */

function Filigrane({ e }: { e: Etablissement }) {
  const initials = (e.sigle || e.nom).replace(/[^\p{L}\p{N}]/gu, '').slice(0, 2).toUpperCase();
  const pid = `fil-${e.id_etablissement}`;
  return (
    <div className="relative h-full w-full overflow-hidden bg-[#F4F4F1]">
      <svg className="absolute inset-0 h-full w-full" aria-hidden>
        <defs>
          <pattern id={pid} width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <line x1="0" y1="0" x2="0" y2="14" stroke="#E4E4DF" strokeWidth="1" />
          </pattern>
        </defs>
        <rect width="100%" height="100%" fill={`url(#${pid})`} />
      </svg>
      <svg viewBox="0 0 120 120" className="absolute left-1/2 top-1/2 h-[70%] -translate-x-1/2 -translate-y-1/2" fill="none" stroke="#D0D0CB" strokeWidth="1.5" strokeLinejoin="round" strokeLinecap="round" aria-hidden>
        <path d="M28 106V30l42-11v87M70 106V46l30 8v52M18 106h86" />
        <path d="M40 44h10M40 58h10M40 72h10M40 86h10M82 66h8M82 80h8M82 94h8" />
      </svg>
      <span className="absolute left-3 top-2.5 text-[11px] font-semibold uppercase tracking-[0.18em] text-[#B8B8B2]">{initials}</span>
    </div>
  );
}

function Cover({ e }: { e: Etablissement }) {
  const [failed, setFailed] = useState(false);
  if (e.photo_url && !failed) {
    return <img src={e.photo_url} alt={e.nom} onError={() => setFailed(true)} className="h-full w-full object-cover" draggable={false} />;
  }
  return <Filigrane e={e} />;
}

/* ───────────── Carte établissement ───────────── */

const iconBtn =
  'flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg border border-[#E7E7E4] bg-white text-[#52525B] transition-colors hover:border-[#111] hover:text-[#111]';

function HotelCard({ e, active, located, onSelect }: { e: Etablissement; active: boolean; located: boolean; onSelect: () => void }) {
  const synced = e.synced === 1;
  const stop = (fn?: () => void) => (ev: MouseEvent) => {
    ev.stopPropagation();
    fn?.();
  };
  return (
    <div
      id={`etab-${e.id_etablissement}`}
      onClick={onSelect}
      className={`cursor-pointer rounded-2xl border bg-white p-2.5 transition-colors duration-200 ${active ? 'border-[#111]' : 'border-[#E7E7E4] hover:border-[#CFCFCA]'}`}
    >
      <div className="relative h-[150px] overflow-hidden rounded-xl">
        <Cover e={e} />
        <div className="absolute left-2.5 top-2.5">
          <Pill statut={e.statut} />
        </div>
        <span
          className="absolute right-2.5 top-2.5 flex h-7 w-7 items-center justify-center rounded-full border border-[#E7E7E4] bg-white text-[#52525B]"
          title={synced ? `Synchronisé le ${fmtDate(e.sync_date)}` : 'Synchronisation en attente'}
        >
          {synced ? <FiCheckCircle size={14} /> : <FiClock size={14} />}
        </span>
      </div>

      <div className="px-1.5 pb-1 pt-3.5">
        <div className="flex items-start justify-between gap-2">
          <h3 className="truncate text-[15px] font-semibold tracking-[-0.01em] text-[#111]">{e.nom}</h3>
          {e.sigle && <span className="shrink-0 rounded-md bg-[#F4F4F5] px-1.5 py-0.5 text-[11px] font-medium text-[#52525B]">{e.sigle}</span>}
        </div>
        <p className="mt-1 flex items-center gap-1.5 truncate text-[12px] text-[#71717A]">
          <FiMapPin size={12} className="shrink-0" />
          {e.ville}, {e.region}
        </p>
        <p className="mt-0.5 truncate text-[12px] text-[#A1A1AA]">{e.type_etablissement}</p>

        <div className="mt-3.5 flex items-end justify-between gap-2 border-t border-[#E7E7E4] pt-3">
          <div className="min-w-0">
            {e.abonnement ? (
              <>
                <div className="truncate text-[14px] font-semibold text-[#111]">{e.abonnement.offre_nom || e.abonnement.plan}</div>
                <div className="text-[11px] text-[#71717A]">{e.abonnement.duree}</div>
              </>
            ) : (
              <div className="text-[12px] text-[#A1A1AA]">Aucun abonnement</div>
            )}
          </div>
          <div className="flex shrink-0 items-center gap-1">
            {e.licence_count !== undefined && (
              <span className="mr-1 flex items-center gap-1 text-[11px] text-[#71717A]">
                <FiKey size={11} />
                {e.licence_count}
              </span>
            )}
            <button className={`${iconBtn} ${located ? '' : 'opacity-40'}`} title={located ? 'Voir sur la carte' : 'Position introuvable'} onClick={stop(onSelect)}>
              <FiTarget size={13} />
            </button>
            <button className={iconBtn} title="Modifier" onClick={stop()}>
              <FiEdit2 size={13} />
            </button>
            <button className={iconBtn} title="Supprimer" onClick={stop()}>
              <FiTrash2 size={13} />
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

/* ───────────── Carte (Leaflet) ───────────── */

function MapController({ points, focus }: { points: Coord[]; focus: Coord | null }) {
  const map = useMap();

  // La carte se redimensionne avec le panneau (réduction de la barre latérale, etc.)
  useEffect(() => {
    const ro = new ResizeObserver(() => map.invalidateSize());
    ro.observe(map.getContainer());
    return () => ro.disconnect();
  }, [map]);

  const key = points.map((p) => p.join(',')).join('|');
  const fk = focus ? focus.join(',') : '';
  useEffect(() => {
    if (focus) {
      map.flyTo(focus, Math.max(map.getZoom(), 13), { duration: 0.8 });
    } else if (points.length === 0) {
      map.setView(DEFAULT_CENTER, 6);
    } else if (points.length === 1) {
      map.setView(points[0], 12);
    } else {
      map.fitBounds(L.latLngBounds(points), { padding: [60, 60], maxZoom: 13 });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, fk, map]);

  return null;
}

const pinIcon = (active: boolean, on: boolean) => {
  const s = active ? 26 : 18;
  return L.divIcon({
    className: '',
    iconSize: [s, s],
    iconAnchor: [s / 2, s / 2],
    html: `<span style="display:block;width:100%;height:100%;box-sizing:border-box;border-radius:50%;background:${on ? '#111' : '#A1A1AA'};border:3px solid #fff;${active ? 'box-shadow:0 0 0 4px rgba(17,17,17,0.18);' : ''}"></span>`,
  });
};

function MapPanel({
  items, selectedId, onSelect, pending, total,
}: {
  items: { e: Etablissement; c: Coord }[];
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  pending: boolean;
  total: number;
}) {
  const sel = items.find((i) => i.e.id_etablissement === selectedId) || null;
  return (
    <div className="relative h-full overflow-hidden rounded-2xl border border-[#E7E7E4] bg-white p-1.5">
      <MapContainer center={DEFAULT_CENTER} zoom={6} zoomControl={false} scrollWheelZoom maxZoom={16} className="h-full w-full rounded-xl" style={{ background: '#EFEFEA' }}>
        {/* Fond gris clair Esri (sans clé d'API) + calque de noms de lieux */}
        <TileLayer
          attribution="Tiles &copy; Esri"
          url="https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Light_Gray_Base/MapServer/tile/{z}/{y}/{x}"
          maxZoom={16}
        />
        <TileLayer
          url="https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Light_Gray_Reference/MapServer/tile/{z}/{y}/{x}"
          maxZoom={16}
        />
        <ZoomControl position="topright" />
        <MapController points={items.map((i) => i.c)} focus={sel ? sel.c : null} />
        {items.map(({ e, c }) => (
          <Marker
            key={e.id_etablissement}
            position={c}
            icon={pinIcon(e.id_etablissement === selectedId, e.statut === 'ACTIF')}
            zIndexOffset={e.id_etablissement === selectedId ? 1000 : 0}
            eventHandlers={{ click: () => onSelect(e.id_etablissement) }}
          >
            <Tooltip direction="top" offset={[0, -10]} opacity={1}>{e.nom}</Tooltip>
          </Marker>
        ))}
      </MapContainer>

      <div className="absolute left-4 top-4 z-[1000] flex items-center gap-2 rounded-full border border-[#E7E7E4] bg-white px-3 py-1.5 text-[12px] font-medium text-[#111]">
        <FiMapPin size={12} />
        {items.length}/{total} localisés
        {pending && <span className="text-[#A1A1AA]">· recherche…</span>}
      </div>

      {sel && (
        <div className="absolute bottom-7 left-4 right-4 z-[1000] flex items-center justify-between gap-3 rounded-xl border border-[#E7E7E4] bg-white p-3">
          <div className="min-w-0">
            <div className="truncate text-[14px] font-semibold text-[#111]">{sel.e.nom}</div>
            <div className="truncate text-[12px] text-[#71717A]">{sel.e.ville}, {sel.e.region}, {sel.e.pays}</div>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <Pill statut={sel.e.statut} />
            <button className={iconBtn} onClick={() => onSelect(null)} aria-label="Fermer">
              <FiX size={13} />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

/* ───────────── Page ───────────── */

export default function EtablissementsPage({ onNotify }: EtablissementsPageProps) {
  const [etablissements, setEtablissements] = useState<Etablissement[]>([]);
  const [loading, setLoading] = useState<boolean>(true);
  const [searchQuery, setSearchQuery] = useState<string>('');
  const [filterStatus, setFilterStatus] = useState<string>('tous');
  const [selectedId, setSelectedId] = useState<string | null>(null);

  // ✅ Récupérer les établissements
  const fetchEtablissements = async () => {
    setLoading(true);
    try {
      const result = await invoke<{ data: Etablissement[] }>('get_all_etablissements');
      const sorted = result.data.sort((a, b) =>
        new Date(b.date_creation).getTime() - new Date(a.date_creation).getTime()
      );
      setEtablissements(sorted);
      onNotify?.(`${sorted.length} établissements chargés`, 'green');
    } catch (error) {
      console.error('Erreur:', error);
      onNotify?.('Erreur lors du chargement des établissements', 'red');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    fetchEtablissements();
  }, []);

  // ✅ Forcer la synchronisation
  const handleForceSync = async () => {
    try {
      await invoke('force_sync_etablissements');
      onNotify?.('Synchronisation forcée lancée', 'green');
      setTimeout(fetchEtablissements, 2000);
    } catch (error) {
      onNotify?.('Erreur lors de la synchronisation', 'red');
    }
  };

  // ✅ Filtrer les établissements
  const q = searchQuery.toLowerCase();
  const filtered = etablissements.filter(e => {
    const matchesSearch = e.nom.toLowerCase().includes(q) ||
                          (e.sigle?.toLowerCase().includes(q) ?? false) ||
                          e.ville.toLowerCase().includes(q);
    const matchesFilter = filterStatus === 'tous' || e.statut === filterStatus;
    return matchesSearch && matchesFilter;
  });

  const { coordOf, pending } = useCoords(etablissements);
  const located = filtered.flatMap((e) => {
    const c = coordOf(e);
    return c ? [{ e, c }] : [];
  });
  const locatedIds = new Set(located.map((l) => l.e.id_etablissement));

  // Quand on sélectionne (carte ou marqueur), la fiche correspondante vient dans la vue
  useEffect(() => {
    if (selectedId) document.getElementById(`etab-${selectedId}`)?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  }, [selectedId]);

  const chips: { k: string; l: string }[] = [
    { k: 'tous', l: 'Tous' },
    { k: 'ACTIF', l: 'Actifs' },
    { k: 'INACTIF', l: 'Inactifs' },
    { k: 'EN_ATTENTE', l: 'En attente' },
    { k: 'SUSPENDU', l: 'Suspendus' },
  ];
  const count = (k: string) => (k === 'tous' ? etablissements.length : etablissements.filter(e => e.statut === k).length);

  return (
    <div className="flex h-full min-h-[480px] flex-col gap-4">
      <style>{`
        .leaflet-container { font-family: inherit; }
        .leaflet-tooltip { border: 1px solid #E7E7E4; border-radius: 8px; box-shadow: none; color: #111; font-size: 12px; font-weight: 500; padding: 4px 9px; }
        .leaflet-tooltip-top:before { border-top-color: #E7E7E4; }
        .leaflet-bar { border: 1px solid #E7E7E4 !important; border-radius: 10px !important; overflow: hidden; box-shadow: none !important; }
        .leaflet-bar a { color: #111; border-bottom-color: #E7E7E4; }
        .leaflet-control-attribution { font-size: 10px; background: rgba(255,255,255,0.85) !important; }
      `}</style>

      {/* En-tête */}
      <div className="flex shrink-0 flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-[28px] font-semibold leading-none tracking-[-0.035em] text-[#111]">Établissements</h2>
          <p className="mt-2 text-[13px] text-[#71717A]">Gestion des établissements et de leurs abonnements</p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={handleForceSync}
            className="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-[#E7E7E4] bg-white px-3.5 text-[13px] font-medium text-[#111] transition-colors hover:border-[#CFCFCA]"
          >
            <FiRefreshCw size={14} />
            Synchroniser
          </button>
          <button className="inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border border-[#111] bg-[#111] px-3.5 text-[13px] font-medium text-white transition-colors hover:bg-[#2A2A2A]">
            <FiPlus size={14} />
            Nouvel établissement
          </button>
        </div>
      </div>

      {/* Recherche & filtres */}
      <div className="flex shrink-0 flex-wrap items-center gap-3">
        <div className="flex min-w-[220px] flex-1 items-center gap-2.5 rounded-[10px] border border-[#E7E7E4] bg-white px-3.5 py-2 transition-colors focus-within:border-[#111] sm:max-w-[320px]">
          <FiSearch size={15} className="text-[#A1A1AA]" />
          <input
            type="text"
            placeholder="Rechercher un établissement..."
            value={searchQuery}
            onChange={(ev) => setSearchQuery(ev.target.value)}
            className="w-full border-none bg-transparent text-[13px] text-[#111] outline-none placeholder:text-[#A1A1AA]"
          />
        </div>
        <div className="flex flex-wrap gap-1.5">
          {chips.map((c) => (
            <button
              key={c.k}
              onClick={() => setFilterStatus(c.k)}
              className={`inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] border px-3.5 text-[13px] font-medium transition-colors ${
                filterStatus === c.k ? 'border-[#111] bg-[#111] text-white' : 'border-[#E7E7E4] bg-white text-[#52525B] hover:border-[#CFCFCA]'
              }`}
            >
              {c.l}
              <span className={`text-[11px] tabular-nums ${filterStatus === c.k ? 'text-white/60' : 'text-[#A1A1AA]'}`}>{count(c.k)}</span>
            </button>
          ))}
        </div>
      </div>

      {/* Corps : liste défilante à gauche, carte fixe à droite */}
      <div className="grid min-h-0 flex-1 gap-4 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
        <div className="min-h-0 overflow-y-auto pr-1">
          {loading ? (
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              {Array.from({ length: 4 }, (_, i) => (
                <div key={i} className="animate-pulse rounded-2xl border border-[#E7E7E4] bg-white p-2.5">
                  <div className="h-[150px] rounded-xl bg-[#F4F4F1]" />
                  <div className="space-y-2 px-1.5 pb-2 pt-4">
                    <div className="h-3.5 w-2/3 rounded bg-[#F4F4F5]" />
                    <div className="h-3 w-1/2 rounded bg-[#F4F4F5]" />
                  </div>
                </div>
              ))}
            </div>
          ) : filtered.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-[#CFCFCA] bg-white py-16">
              <span className="mb-3 flex h-10 w-10 items-center justify-center rounded-xl border border-[#E7E7E4] text-[#A1A1AA]">
                <FiSearch size={18} />
              </span>
              <p className="text-[14px] font-medium text-[#111]">Aucun établissement trouvé</p>
              <p className="mt-1 text-[12px] text-[#71717A]">Essayez une autre recherche ou un autre filtre.</p>
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-4 pb-1 sm:grid-cols-2">
              {filtered.map((etab) => (
                <HotelCard
                  key={etab.id_etablissement}
                  e={etab}
                  active={etab.id_etablissement === selectedId}
                  located={locatedIds.has(etab.id_etablissement)}
                  onSelect={() => setSelectedId(etab.id_etablissement === selectedId ? null : etab.id_etablissement)}
                />
              ))}
            </div>
          )}
        </div>

        <div className="hidden min-h-0 lg:block">
          <MapPanel items={located} selectedId={selectedId} onSelect={setSelectedId} pending={pending} total={filtered.length} />
        </div>
      </div>
    </div>
  );
}