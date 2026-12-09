import { useState, useEffect, useRef } from 'react';
import type { ElementType, ReactNode } from 'react';
import * as echarts from 'echarts';
import type { EChartsOption } from 'echarts';
import {
  FiDollarSign, FiUsers, FiKey, FiPercent, FiActivity, FiClock, FiTrendingUp,
  FiArrowUp, FiArrowDown, FiArrowUpRight, FiRefreshCw, FiDownload,
  FiAlertCircle, FiCheckCircle, FiXCircle, FiPause, FiPlay, FiCpu, FiGrid,
} from 'react-icons/fi';
import { HiOutlinePresentationChartLine, HiOutlineChartPie } from 'react-icons/hi';
import { RiUserStarLine } from 'react-icons/ri';

/* ───────────── Types ───────────── */

interface ChartData {
  month: string;
  revenue: number;
  users: number;
}

interface DonutData {
  label: string;
  value: number;
  color: string;
}

interface ActivityItem {
  id: number;
  dot: string;
  text: ReactNode;
  time: string;
  icon?: ElementType;
}

interface RiskClient {
  id: number;
  name: string;
  school: string;
  status: string;
  alert?: string;
}

interface StatCardProps {
  label: string;
  value: string;
  unit?: string;
  change?: { value: string; positive: boolean };
  icon: ElementType;
  color: string;
  delay: number;
}

interface StatusBadgeProps {
  status: string;
}

interface DashboardProps {
  onNotify?: (message: string, type: 'green' | 'red' | 'amber' | 'blue') => void;
}

interface TelemetryTile {
  label: string;
  value: string;
  unit?: string;
  delta: string;
  up: boolean;
  good: boolean;
  data: number[];
}

/* ───────────── Données ───────────── */

const chartData: ChartData[] = [
  { month: 'Sep', revenue: 4200, users: 210 },
  { month: 'Oct', revenue: 5100, users: 245 },
  { month: 'Nov', revenue: 4800, users: 230 },
  { month: 'Dec', revenue: 6200, users: 287 },
  { month: 'Jan', revenue: 7400, users: 320 },
  { month: 'Fév', revenue: 8100, users: 357 },
];

const donutData: DonutData[] = [
  { label: 'Enterprise', value: 47, color: '#388bfd' },
  { label: 'Premium', value: 35, color: '#39d353' },
  { label: 'Basic', value: 18, color: '#e3b341' },
];

const recentActivity: ActivityItem[] = [
  { id: 1, dot: '#39d353', text: <><strong>Lycée Victor Hugo</strong> a renouvelé son abonnement Enterprise</>, time: 'Il y a 2 min', icon: FiCheckCircle },
  { id: 2, dot: '#388bfd', text: <><strong>IUT de Bordeaux</strong> a activé 12 nouvelles licences</>, time: 'Il y a 18 min', icon: FiUsers },
  { id: 3, dot: '#e3b341', text: <><strong>École Pasteur</strong> — paiement en attente depuis 5 jours</>, time: 'Il y a 1h', icon: FiClock },
  { id: 4, dot: '#39d353', text: <><strong>Collège Jean Moulin</strong> a mis à jour vers v4.1.0</>, time: 'Il y a 3h', icon: FiTrendingUp },
  { id: 5, dot: '#f85149', text: <><strong>Lycée Rodin</strong> — abonnement suspendu (impayé)</>, time: 'Il y a 6h', icon: FiAlertCircle },
  { id: 6, dot: '#a5a0e8', text: <><strong>Nouvelle inscription</strong> — École Montessori</>, time: 'Il y a 8h', icon: RiUserStarLine },
];

const riskClients: RiskClient[] = [
  { id: 1, name: 'Sophie Martin', school: 'École Primaire Pasteur', status: 'inactive', alert: 'Paiement en retard' },
  { id: 2, name: 'Thomas Renard', school: 'Lycée Technique Rodin', status: 'suspended', alert: 'Abonnement suspendu' },
  { id: 3, name: 'Isabelle Petit', school: 'École Montessori', status: 'pending', alert: 'Inscription incomplète' },
  { id: 4, name: 'Nicolas Bernard', school: 'Lycée International', status: 'inactive', alert: 'Non connecté depuis 30 jours' },
];

/* Séries déterministes (même rendu à chaque chargement) */
function makeSeries(seed: number, base: number, amp: number, trend = 0, n = 28): number[] {
  return Array.from({ length: n }, (_, i) => {
    const wave = Math.sin(i / 3 + seed) * amp + Math.sin(i * 1.7 + seed * 3) * amp * 0.35;
    const noise = (Math.abs(Math.sin(seed * 12.9898 + i * 78.233)) - 0.5) * amp * 0.5;
    return Math.round((base + wave + noise + trend * i) * 10) / 10;
  });
}

const telemetryTiles: TelemetryTile[] = [
  { label: 'Connexions / min', value: '412', delta: '+6.1%', up: true, good: true, data: makeSeries(1, 60, 9, 0.6) },
  { label: 'Licences activées', value: '1 240', delta: '+4.2%', up: true, good: true, data: makeSeries(2, 40, 7, 0.9) },
  { label: 'Paiements traités', value: '38', delta: '-2.4%', up: false, good: false, data: makeSeries(3, 55, 10, -0.4) },
  { label: 'Taux d’erreur API', value: '0,12', unit: '%', delta: '-0,03', up: false, good: true, data: makeSeries(4, 50, 8, -0.7) },
];

/* Carte de chaleur : 7 jours × 24 heures */
const DAYS = ['Lun', 'Mar', 'Mer', 'Jeu', 'Ven', 'Sam', 'Dim'];
const HOURS = Array.from({ length: 24 }, (_, h) => `${h}h`);
const heatData: [number, number, number][] = (() => {
  const out: [number, number, number][] = [];
  for (let d = 0; d < 7; d++) {
    for (let h = 0; h < 24; h++) {
      const peak = Math.exp(-Math.pow(h - 10.5, 2) / 7) + 0.85 * Math.exp(-Math.pow(h - 15, 2) / 9) + 0.18 * Math.exp(-Math.pow(h - 21, 2) / 6);
      const weekend = d >= 5 ? 0.3 : d === 4 ? 0.85 : 1;
      const jitter = 0.88 + Math.abs(Math.sin(d * 7.3 + h * 2.1)) * 0.24;
      out.push([h, d, Math.round(Math.min(100, peak * 92 * weekend * jitter))]);
    }
  }
  return out;
})();

/* ───────────── Charte noir & blanc ───────────── */

const C = {
  page: '#F4F4F1',
  line: '#E7E7E4',
  lineHover: '#CFCFCA',
  ink: '#111111',
  soft: '#71717A',
  faint: '#A1A1AA',
  wash: '#F4F4F5',
};
const SHADES = ['#111111', '#7C7C80', '#D4D4D8']; // donut : du plus foncé au plus clair
const TOTAL_CLIENTS = '287';
const FONT = "'DM Sans', ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif";

const card = 'min-w-0 rounded-2xl border border-[#E7E7E4] bg-white';
const btnBase =
  'inline-flex h-9 cursor-pointer items-center gap-2 rounded-[10px] px-3.5 text-[13px] font-medium transition-all duration-200';

/* ───────────── Petits éléments ───────────── */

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

function CardHead({ icon, title, sub, right }: { icon: ElementType; title: string; sub?: string; right?: ReactNode }) {
  return (
    <div className="mb-5 flex flex-wrap items-start justify-between gap-3">
      <div className="flex min-w-0 items-start gap-3">
        <IconBox icon={icon} />
        <div>
          <h3 className="text-[14px] font-semibold leading-tight tracking-[-0.01em] text-[#111]">{title}</h3>
          {sub && <p className="mt-0.5 text-[12px] text-[#71717A]">{sub}</p>}
        </div>
      </div>
      {right}
    </div>
  );
}

// Code-barres décoratif, déterministe (même rendu à chaque chargement)
function Bars({ seed }: { seed: number }) {
  return (
    <div className="flex h-6 items-end gap-[2px]" aria-hidden>
      {Array.from({ length: 18 }, (_, i) => {
        const h = 35 + Math.abs(Math.sin(seed * 12.9898 + i * 78.233)) * 65;
        return <span key={i} className="w-[2px] rounded-[1px]" style={{ height: `${h}%`, background: i < 12 ? C.ink : '#D4D4D8' }} />;
      })}
    </div>
  );
}

function StatusBadge({ status }: StatusBadgeProps) {
  const dark = 'border-[#111] bg-[#111] text-white';
  const light = 'border-[#D4D4D8] bg-white text-[#111]';
  const muted = 'border-[#E7E7E4] bg-[#F4F4F5] text-[#71717A]';
  const cfg: Record<string, { cls: string; label: string; icon: ElementType }> = {
    active: { cls: light, label: 'Actif', icon: FiCheckCircle },
    paid: { cls: light, label: 'Payé', icon: FiCheckCircle },
    pending: { cls: muted, label: 'En attente', icon: FiClock },
    inactive: { cls: muted, label: 'Inactif', icon: FiXCircle },
    cancelled: { cls: muted, label: 'Annulé', icon: FiXCircle },
    suspended: { cls: dark, label: 'Suspendu', icon: FiAlertCircle },
    overdue: { cls: dark, label: 'En retard', icon: FiAlertCircle },
  };
  const c = cfg[status] || { cls: muted, label: status, icon: FiAlertCircle };
  const Icon = c.icon;
  return (
    <span className={`inline-flex shrink-0 items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-medium ${c.cls}`}>
      <Icon size={11} />
      {c.label}
    </span>
  );
}

function StatCard({ label, value, unit = '', change, icon, delay, seed }: StatCardProps & { seed: number }) {
  return (
    <div
      className={`${card} dj-anim group relative p-5 opacity-0 animate-[slideUp_0.5s_ease_forwards] transition-colors duration-300 hover:border-[#CFCFCA]`}
      style={{ animationDelay: `${delay}s` }}
    >
      <div className="mb-6 flex items-center justify-between">
        <span className="text-[13px] font-medium text-[#71717A]">{label}</span>
        <IconBox icon={icon} />
      </div>
      <div className="mb-5 flex items-baseline gap-1.5">
        <span className="text-[34px] font-semibold leading-none tracking-[-0.035em] text-[#111]">{value}</span>
        {unit && <span className="text-[15px] font-medium text-[#71717A]">{unit}</span>}
      </div>
      <div className="flex items-end justify-between gap-3">
        {change ? (
          <div className="flex items-center gap-2">
            <span
              className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                change.positive ? 'bg-[#F4F4F5] text-[#111]' : 'bg-[#111] text-white'
              }`}
            >
              {change.positive ? <FiArrowUp size={11} /> : <FiArrowDown size={11} />}
              {change.value}
            </span>
            <span className="hidden whitespace-nowrap text-[11px] text-[#A1A1AA] min-[1500px]:inline">vs mois dernier</span>
          </div>
        ) : (
          <span />
        )}
        <Bars seed={seed} />
      </div>
    </div>
  );
}

/* ───────────── Graphiques ECharts ───────────── */

const tooltipBase = {
  backgroundColor: '#FFFFFF',
  borderColor: C.line,
  borderWidth: 1,
  padding: [8, 12],
  textStyle: { color: C.ink, fontSize: 12 },
  extraCssText: 'box-shadow:0 8px 24px -8px rgba(0,0,0,0.12);border-radius:10px;',
};

function useChart(build: () => EChartsOption, deps: unknown[]) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!ref.current) return;
    const chart = echarts.init(ref.current);
    chart.setOption({ textStyle: { fontFamily: FONT }, ...build() });
    const ro = new ResizeObserver(() => chart.resize());
    ro.observe(ref.current);
    return () => {
      ro.disconnect();
      chart.dispose();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return ref;
}

function EChartsBarChart({ data }: { data: ChartData[] }) {
  const ref = useChart(
    () => ({
      tooltip: {
        ...tooltipBase,
        trigger: 'axis',
        axisPointer: { type: 'shadow', shadowStyle: { color: 'rgba(17,17,17,0.04)' } },
        formatter: (p: any) =>
          `<div style="font-weight:600;margin-bottom:4px">${p[0].axisValue}</div>` +
          p.map((s: any) => `${s.marker} ${s.seriesName} : <b>${s.seriesName === 'Revenus' ? s.value + ' €' : s.value}</b>`).join('<br/>'),
      },
      grid: { left: 0, right: 0, top: 16, bottom: 0, containLabel: true },
      xAxis: {
        type: 'category',
        data: data.map((d) => d.month),
        axisLabel: { color: C.faint, fontSize: 11, margin: 12 },
        axisLine: { show: false },
        axisTick: { show: false },
      },
      yAxis: [
        {
          type: 'value',
          splitNumber: 4,
          splitLine: { lineStyle: { color: C.line, type: 'dashed' } },
          axisLabel: { color: C.faint, fontSize: 11, formatter: (v: number) => (v >= 1000 ? `${v / 1000}k` : `${v}`) },
        },
        { type: 'value', splitLine: { show: false }, axisLabel: { show: false }, min: 0 },
      ],
      series: [
        {
          name: 'Revenus',
          type: 'bar',
          data: data.map((d) => d.revenue),
          barWidth: 26,
          itemStyle: { color: '#D9D9D6', borderRadius: [6, 6, 0, 0] },
          emphasis: { itemStyle: { color: C.ink } },
        },
        {
          name: 'Utilisateurs',
          type: 'line',
          yAxisIndex: 1,
          data: data.map((d) => d.users),
          smooth: 0.3,
          symbol: 'circle',
          symbolSize: 7,
          lineStyle: { color: C.ink, width: 2 },
          itemStyle: { color: '#FFFFFF', borderColor: C.ink, borderWidth: 2 },
          z: 5,
        },
      ],
      animationDuration: 900,
      animationEasing: 'cubicOut',
    }),
    [data],
  );
  return <div ref={ref} className="h-[300px] w-full" />;
}

function EChartsDonutChart({ data }: { data: DonutData[] }) {
  const ref = useChart(
    () => ({
      tooltip: { ...tooltipBase, trigger: 'item', formatter: '{b} : <b>{c}%</b>' },
      series: [
        {
          name: 'Répartition des plans',
          type: 'pie',
          radius: ['64%', '84%'],
          padAngle: 2,
          avoidLabelOverlap: false,
          itemStyle: { borderRadius: 5, borderColor: '#FFFFFF', borderWidth: 2 },
          label: { show: false },
          emphasis: { scale: true, scaleSize: 5 },
          data: data.map((it, i) => ({ value: it.value, name: it.label, itemStyle: { color: SHADES[i % SHADES.length] } })),
          animationDuration: 900,
          animationEasing: 'cubicOut',
        },
      ],
    }),
    [data],
  );
  return (
    <div className="relative mx-auto h-[220px] w-full max-w-[260px]">
      <div ref={ref} className="h-full w-full" />
      <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center">
        <span className="text-[34px] font-semibold leading-none tracking-[-0.035em] text-[#111]">{TOTAL_CLIENTS}</span>
        <span className="mt-1.5 text-[12px] text-[#71717A]">Clients actifs</span>
      </div>
    </div>
  );
}

/* ───────────── Télémétrie en direct ───────────── */

const WINDOW = 60; // nombre de points visibles
const TICK = 1500; // ms entre deux mesures
const timeLabel = (ms: number) => new Date(ms).toLocaleTimeString('fr-FR', { hour12: false });
const signal = (i: number) => 52 + 14 * Math.sin(i / 7) + 7 * Math.sin(i / 2.3) + (Math.random() - 0.5) * 6;
const movingAvg = (v: number[], w = 8) =>
  v.map((_, i) => {
    const s = v.slice(Math.max(0, i - w + 1), i + 1);
    return Math.round((s.reduce((a, b) => a + b, 0) / s.length) * 10) / 10;
  });
const r1 = (n: number) => Math.round(n * 10) / 10;

function useSessionClock() {
  const [s, setS] = useState(0);
  useEffect(() => {
    const id = setInterval(() => setS((x) => x + 1), 1000);
    return () => clearInterval(id);
  }, []);
  const p = (n: number) => String(n).padStart(2, '0');
  return `T+ ${p(Math.floor(s / 3600))}:${p(Math.floor((s % 3600) / 60))}:${p(s % 60)}`;
}

function liveOption(t: string[], v: number[]): EChartsOption {
  const ma = movingAvg(v);
  const last = v.length - 1;
  return {
    animationDuration: 600,
    animationDurationUpdate: 500,
    animationEasingUpdate: 'linear',
    tooltip: {
      ...tooltipBase,
      trigger: 'axis',
      axisPointer: { type: 'line', lineStyle: { color: C.ink, width: 1, type: 'dashed' } },
      formatter: (p: any) => {
        const rows = (p as any[]).filter((s) => s.seriesType !== 'effectScatter');
        return (
          `<div style="font-weight:600;margin-bottom:4px">${rows[0].axisValue}</div>` +
          rows.map((s) => `${s.marker} ${s.seriesName} : <b>${Math.round(s.value)}</b>`).join('<br/>')
        );
      },
    },
    grid: { left: 0, right: 8, top: 12, bottom: 0, containLabel: true },
    xAxis: {
      type: 'category',
      boundaryGap: false,
      data: t,
      axisLine: { lineStyle: { color: C.line } },
      axisTick: { show: false },
      axisLabel: { color: C.faint, fontSize: 10, margin: 12, hideOverlap: true },
      splitLine: { show: true, interval: 9, lineStyle: { color: C.line, type: 'dashed' } },
    },
    yAxis: {
      type: 'value',
      min: 0,
      max: 100,
      splitNumber: 4,
      axisLabel: { color: C.faint, fontSize: 10 },
      splitLine: { lineStyle: { color: C.line, type: 'dashed' } },
    },
    series: [
      {
        name: 'Événements',
        type: 'line',
        data: v,
        smooth: 0.35,
        symbol: 'none',
        lineStyle: { color: C.ink, width: 2 },
        areaStyle: {
          color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
            { offset: 0, color: 'rgba(17,17,17,0.16)' },
            { offset: 1, color: 'rgba(17,17,17,0)' },
          ]),
        },
        z: 3,
      },
      {
        name: 'Moyenne mobile',
        type: 'line',
        data: ma,
        smooth: 0.5,
        symbol: 'none',
        lineStyle: { color: '#A1A1AA', width: 1.5, type: 'dashed' },
        z: 2,
      },
      {
        name: 'Dernière mesure',
        type: 'effectScatter',
        data: [[t[last], v[last]]],
        symbolSize: 7,
        rippleEffect: { scale: 4.5, brushType: 'stroke', period: 3 },
        itemStyle: { color: C.ink },
        tooltip: { show: false },
        z: 6,
      },
    ],
  };
}

function LiveChart({ running, onStats }: { running: boolean; onStats: (s: { now: number; delta: number; peak: number; avg: number }) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const chartRef = useRef<echarts.ECharts | null>(null);
  const store = useRef<{ t: string[]; v: number[]; n: number }>(null as any);

  if (!store.current) {
    const now = Date.now();
    const v = Array.from({ length: WINDOW }, (_, i) => r1(signal(i)));
    const t = Array.from({ length: WINDOW }, (_, i) => timeLabel(now - (WINDOW - 1 - i) * TICK));
    store.current = { t, v, n: WINDOW };
  }

  const publish = () => {
    const { v } = store.current;
    const ref40 = v[Math.max(0, v.length - 41)];
    onStats({
      now: Math.round(v[v.length - 1]),
      delta: ((v[v.length - 1] - ref40) / ref40) * 100,
      peak: Math.round(Math.max(...v)),
      avg: Math.round(v.reduce((a, b) => a + b, 0) / v.length),
    });
  };

  // Initialisation unique du graphique
  useEffect(() => {
    if (!ref.current) return;
    const chart = echarts.init(ref.current);
    chartRef.current = chart;
    chart.setOption({ textStyle: { fontFamily: FONT }, ...liveOption(store.current.t, store.current.v) });
    publish();
    const ro = new ResizeObserver(() => chart.resize());
    ro.observe(ref.current);
    return () => {
      ro.disconnect();
      chart.dispose();
      chartRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Flux de données en direct
  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => {
      const s = store.current;
      s.n += 1;
      s.v = [...s.v.slice(1), r1(signal(s.n))];
      s.t = [...s.t.slice(1), timeLabel(Date.now())];
      const last = s.v.length - 1;
      chartRef.current?.setOption({
        xAxis: { data: s.t },
        series: [{ data: s.v }, { data: movingAvg(s.v) }, { data: [[s.t[last], s.v[last]]] }],
      });
      publish();
    }, TICK);
    return () => clearInterval(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [running]);

  return <div ref={ref} className="h-[260px] w-full" />;
}

function Spark({ data }: { data: number[] }) {
  const ref = useChart(
    () => ({
      grid: { left: 0, right: 0, top: 3, bottom: 3 },
      xAxis: { type: 'category', show: false, boundaryGap: false, data: data.map((_, i) => i) },
      yAxis: { type: 'value', show: false, min: 'dataMin', max: 'dataMax' },
      series: [
        {
          type: 'line',
          data,
          smooth: 0.4,
          symbol: 'none',
          lineStyle: { color: C.ink, width: 1.5 },
          areaStyle: {
            color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
              { offset: 0, color: 'rgba(17,17,17,0.12)' },
              { offset: 1, color: 'rgba(17,17,17,0)' },
            ]),
          },
          markPoint: {
            symbol: 'circle',
            symbolSize: 6,
            itemStyle: { color: C.ink },
            label: { show: false },
            data: [{ coord: [data.length - 1, data[data.length - 1]] }],
          },
        },
      ],
      animationDuration: 1100,
      animationEasing: 'cubicOut',
    }),
    [data],
  );
  return <div ref={ref} className="h-11 w-full" />;
}

function LiveTelemetry() {
  const [running, setRunning] = useState(true);
  const [stats, setStats] = useState({ now: 0, delta: 0, peak: 0, avg: 0 });
  const clock = useSessionClock();

  return (
    <div className={`${card} p-6`}>
      <CardHead
        icon={FiActivity}
        title="Télémétrie en direct"
        sub="Événements de la plateforme, mesure toutes les 1,5 s"
        right={
          <div className="flex items-center gap-2">
            <span className="hidden items-center gap-2 rounded-full border border-[#E7E7E4] bg-[#F4F4F5] px-2.5 py-1 text-[11px] font-medium tabular-nums text-[#52525B] min-[560px]:inline-flex">
              <span className="relative flex h-1.5 w-1.5">
                {running && <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[#111] opacity-40" />}
                <span className={`relative inline-flex h-1.5 w-1.5 rounded-full ${running ? 'bg-[#111]' : 'bg-[#A1A1AA]'}`} />
              </span>
              {clock}
            </span>
            <button
              className="flex h-8 cursor-pointer items-center gap-1.5 rounded-lg border border-[#E7E7E4] bg-white px-2.5 text-[12px] font-medium text-[#52525B] transition-colors hover:border-[#CFCFCA] hover:text-[#111]"
              onClick={() => setRunning((r) => !r)}
              aria-pressed={!running}
            >
              {running ? <FiPause size={12} /> : <FiPlay size={12} />}
              {running ? 'Pause' : 'Reprendre'}
            </button>
          </div>
        }
      />

      {/* Lecture instantanée */}
      <div className="mb-3 flex flex-wrap items-end justify-between gap-x-8 gap-y-3">
        <div className="flex items-baseline gap-3">
          <span className="text-[44px] font-semibold leading-none tracking-[-0.04em] tabular-nums text-[#111]">{stats.now}</span>
          <span className="text-[13px] text-[#71717A]">événements / min</span>
          <span
            className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums ${
              stats.delta >= 0 ? 'bg-[#F4F4F5] text-[#111]' : 'bg-[#111] text-white'
            }`}
          >
            {stats.delta >= 0 ? <FiArrowUp size={11} /> : <FiArrowDown size={11} />}
            {Math.abs(stats.delta).toFixed(1)}%
          </span>
        </div>
        <div className="flex gap-6">
          {[
            { l: 'Pic', v: stats.peak },
            { l: 'Moyenne', v: stats.avg },
            { l: 'Fenêtre', v: '90 s' },
          ].map((m) => (
            <div key={m.l}>
              <div className="text-[11px] text-[#A1A1AA]">{m.l}</div>
              <div className="text-[15px] font-semibold tabular-nums text-[#111]">{m.v}</div>
            </div>
          ))}
        </div>
      </div>

      <LiveChart running={running} onStats={setStats} />

      <div className="mt-2 flex gap-4">
        <span className="flex items-center gap-1.5 text-[11px] text-[#71717A]"><span className="h-0.5 w-4 rounded bg-[#111]" />Événements</span>
        <span className="flex items-center gap-1.5 text-[11px] text-[#71717A]"><span className="h-0 w-4 border-t-2 border-dashed border-[#A1A1AA]" />Moyenne mobile</span>
      </div>

      {/* Mini courbes */}
      <div className="dj-tiles mt-5 border-t border-[#E7E7E4] pt-5">
        {telemetryTiles.map((t) => (
          <div key={t.label} className="rounded-xl border border-[#E7E7E4] p-3.5 transition-colors hover:border-[#CFCFCA]">
            <div className="mb-2 flex items-center justify-between gap-2">
              <span className="truncate text-[12px] text-[#71717A]">{t.label}</span>
              <span
                className={`inline-flex shrink-0 items-center gap-0.5 rounded-full px-1.5 py-0.5 text-[10px] font-semibold ${
                  t.good ? 'bg-[#F4F4F5] text-[#111]' : 'bg-[#111] text-white'
                }`}
              >
                {t.up ? <FiArrowUp size={9} /> : <FiArrowDown size={9} />}
                {t.delta}
              </span>
            </div>
            <div className="mb-1.5 flex items-baseline gap-1">
              <span className="text-[22px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-[#111]">{t.value}</span>
              {t.unit && <span className="text-[12px] text-[#71717A]">{t.unit}</span>}
            </div>
            <Spark data={t.data} />
          </div>
        ))}
      </div>
    </div>
  );
}

/* ───────────── Santé de la plateforme (jauge) ───────────── */

function HealthGauge() {
  const ref = useChart(
    () => ({
      series: [
        {
          // anneau de graduations
          type: 'gauge',
          startAngle: 210,
          endAngle: -30,
          min: 0,
          max: 100,
          radius: '80%',
          center: ['50%', '58%'],
          splitNumber: 10,
          axisLine: { lineStyle: { width: 0 } },
          splitLine: { length: 6, distance: 0, lineStyle: { color: '#CFCFCA', width: 1.5 } },
          axisTick: { length: 3, distance: 0, splitNumber: 4, lineStyle: { color: '#E1E1DE', width: 1 } },
          axisLabel: { show: false },
          pointer: { show: false },
          detail: { show: false },
          silent: true,
        },
        {
          // arc de progression
          type: 'gauge',
          startAngle: 210,
          endAngle: -30,
          min: 0,
          max: 100,
          radius: '100%',
          center: ['50%', '58%'],
          progress: { show: true, width: 10, roundCap: true, itemStyle: { color: C.ink } },
          axisLine: { roundCap: true, lineStyle: { width: 10, color: [[1, '#EDEDEA']] } },
          pointer: { show: false },
          axisTick: { show: false },
          splitLine: { show: false },
          axisLabel: { show: false },
          anchor: { show: false },
          title: { show: false },
          detail: {
            valueAnimation: true,
            offsetCenter: [0, '-2%'],
            fontSize: 36,
            fontWeight: 600,
            color: C.ink,
            formatter: '{value}%',
          },
          data: [{ value: 98.2 }],
          animationDuration: 1400,
          animationEasing: 'cubicOut',
        },
      ],
    }),
    [],
  );

  const metrics = [
    { l: 'Disponibilité', v: '99,98 %', p: 99.98 },
    { l: 'Latence API (p95)', v: '142 ms', p: 28 },
    { l: 'Charge serveurs', v: '37 %', p: 37 },
  ];

  return (
    <div className={`${card} flex flex-col p-6`}>
      <CardHead icon={FiCpu} title="Santé de la plateforme" sub="Indice global des 24 dernières heures" />
      <div ref={ref} className="mx-auto h-[210px] w-full max-w-[280px]" />
      <div className="mt-2 flex-1">
        {metrics.map((m) => (
          <div key={m.l} className="border-t border-[#E7E7E4] py-3">
            <div className="mb-2 flex items-center justify-between">
              <span className="text-[12px] text-[#71717A]">{m.l}</span>
              <span className="text-[13px] font-semibold tabular-nums text-[#111]">{m.v}</span>
            </div>
            <div className="h-1 w-full overflow-hidden rounded-full bg-[#EDEDEA]">
              <div className="h-full rounded-full bg-[#111] transition-all duration-1000" style={{ width: `${m.p}%` }} />
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

/* ───────────── Carte de chaleur d'activité ───────────── */

function HeatmapChart() {
  const ref = useChart(
    () => ({
      tooltip: {
        ...tooltipBase,
        trigger: 'item',
        formatter: (p: any) =>
          `<div style="font-weight:600;margin-bottom:2px">${DAYS[p.value[1]]} · ${p.value[0]}h</div><b>${p.value[2]}</b> événements / min`,
      },
      grid: { left: 34, right: 0, top: 4, bottom: 26 },
      xAxis: {
        type: 'category',
        data: HOURS,
        splitArea: { show: false },
        axisLine: { show: false },
        axisTick: { show: false },
        axisLabel: { color: C.faint, fontSize: 10, interval: 2, margin: 10 },
      },
      yAxis: {
        type: 'category',
        data: DAYS,
        inverse: true,
        axisLine: { show: false },
        axisTick: { show: false },
        axisLabel: { color: C.faint, fontSize: 11 },
      },
      visualMap: {
        show: false,
        min: 0,
        max: 100,
        inRange: { color: ['#F1F1EE', '#D4D4D0', '#8A8A8E', '#111111'] },
      },
      series: [
        {
          type: 'heatmap',
          data: heatData,
          itemStyle: { borderColor: '#FFFFFF', borderWidth: 3, borderRadius: 5 },
          emphasis: { itemStyle: { borderColor: C.ink, borderWidth: 1.5 } },
          animationDuration: 900,
        },
      ],
    }),
    [],
  );
  return <div ref={ref} className="h-[250px] w-full" />;
}

/* ───────────── Page ───────────── */

export default function Dashboard({ onNotify = () => {} }: DashboardProps) {
  const [timeRange, setTimeRange] = useState<'week' | 'month' | 'year'>('month');

  const stats: StatCardProps[] = [
    { label: 'Revenus Mensuels', value: '8 100', unit: '€', change: { value: '+9.4%', positive: true }, icon: FiDollarSign, color: '#388bfd', delay: 0 },
    { label: 'Clients Actifs', value: '287', change: { value: '+11.4%', positive: true }, icon: FiUsers, color: '#39d353', delay: 0.08 },
    { label: 'Clés Activées', value: '1 240', change: { value: '+4.2%', positive: true }, icon: FiKey, color: '#a5a0e8', delay: 0.16 },
    { label: 'Taux de Rétention', value: '94.2', unit: '%', change: { value: '-0.8%', positive: false }, icon: FiPercent, color: '#e3b341', delay: 0.24 },
  ];

  const ranges: { k: 'week' | 'month' | 'year'; l: string }[] = [
    { k: 'week', l: 'Semaine' },
    { k: 'month', l: 'Mois' },
    { k: 'year', l: 'Année' },
  ];

  return (
    <div className="dj-root w-full min-w-0 text-[#111] animate-[fadeIn_0.4s_ease]" style={{ fontFamily: FONT }}>
      <style>{`
        @keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } }
        @keyframes slideUp { from { opacity: 0; transform: translateY(14px); } to { opacity: 1; transform: translateY(0); } }
        button, input { font-family: inherit; }
        .spin-on-hover:hover { animation: spin 1s linear infinite; }
        @keyframes spin { to { transform: rotate(360deg); } }
        .dj-root { container-type: inline-size; }
        .dj-stats, .dj-split, .dj-tiles, .dj-risk { display: grid; gap: 1rem; }
        .dj-tiles { gap: 0.75rem; }
        .dj-risk { gap: 0.75rem; }
        .dj-stats { grid-template-columns: repeat(4, minmax(0, 1fr)); }
        .dj-split { grid-template-columns: minmax(0, 2fr) minmax(0, 1fr); }
        .dj-tiles { grid-template-columns: repeat(2, minmax(0, 1fr)); }
        .dj-risk  { grid-template-columns: repeat(4, minmax(0, 1fr)); }
        @container (min-width: 900px) { .dj-tiles { grid-template-columns: repeat(4, minmax(0, 1fr)); } }
        @container (min-width: 560px) and (max-width: 759px) { .dj-tiles { grid-template-columns: repeat(4, minmax(0, 1fr)); } }
        @container (max-width: 759px) {
          .dj-split { grid-template-columns: minmax(0, 1fr); }
          .dj-stats, .dj-risk { grid-template-columns: repeat(2, minmax(0, 1fr)); }
        }
        @container (max-width: 459px) { .dj-stats, .dj-risk, .dj-tiles { grid-template-columns: minmax(0, 1fr); } }
        @media (prefers-reduced-motion: reduce) { .dj-anim { animation: none !important; opacity: 1 !important; } }
      `}</style>

      {/* En-tête */}
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4 max-[768px]:flex-col max-[768px]:items-start">
        <div>
          <p className="mb-2 flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.16em] text-[#71717A]">
            <HiOutlinePresentationChartLine size={15} />
            Tableau de bord
          </p>
          <h1 className="text-[30px] font-semibold leading-none tracking-[-0.035em]">Vue d'ensemble</h1>
          <p className="mt-2.5 flex items-center gap-2 text-[13px] text-[#71717A]">
            <span className="relative flex h-1.5 w-1.5">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[#111] opacity-40" />
              <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-[#111]" />
            </span>
            Mis à jour en temps réel
          </p>
        </div>

        <div className="flex flex-wrap gap-2 max-[768px]:w-full">
          <div className="flex gap-0.5 rounded-[10px] border border-[#E7E7E4] bg-white p-0.5">
            {ranges.map((r) => (
              <button
                key={r.k}
                onClick={() => setTimeRange(r.k)}
                className={`h-8 cursor-pointer rounded-lg px-3.5 text-[12px] font-medium transition-all duration-200 ${
                  timeRange === r.k ? 'bg-[#111] text-white' : 'bg-transparent text-[#71717A] hover:text-[#111]'
                }`}
              >
                {r.l}
              </button>
            ))}
          </div>
          <button
            className={`${btnBase} border border-[#E7E7E4] bg-white text-[#111] hover:border-[#CFCFCA]`}
            onClick={() => onNotify('Données actualisées', 'green')}
          >
            <FiRefreshCw size={14} className="spin-on-hover" /> Actualiser
          </button>
          <button className={`${btnBase} border border-[#111] bg-[#111] text-white hover:bg-[#2A2A2A]`} onClick={() => onNotify('Export du dashboard', 'blue')}>
            <FiDownload size={14} /> Exporter
          </button>
        </div>
      </div>

      {/* Statistiques */}
      <div className="dj-stats mb-4">
        {stats.map((s, i) => (
          <StatCard key={s.label} {...s} seed={i + 1} />
        ))}
      </div>

      {/* Graphiques */}
      <div className="dj-split mb-4">
        <div className={`${card} p-6`}>
          <CardHead
            icon={HiOutlinePresentationChartLine}
            title="Revenus & Utilisateurs"
            sub="Évolution sur les 6 derniers mois"
            right={
              <div className="flex gap-4 pt-1">
                <span className="flex items-center gap-1.5 text-[11px] text-[#71717A]"><span className="h-2 w-2 rounded-[2px] bg-[#D9D9D6]" />Revenus</span>
                <span className="flex items-center gap-1.5 text-[11px] text-[#71717A]"><span className="h-2 w-2 rounded-full border-2 border-[#111] bg-white" />Utilisateurs</span>
              </div>
            }
          />
          <EChartsBarChart data={chartData} />
        </div>

        <div className={`${card} p-6`}>
          <CardHead icon={HiOutlineChartPie} title="Répartition des plans" sub="Par abonnement actif" />
          <EChartsDonutChart data={donutData} />
          <div className="mt-5">
            {donutData.map((item, i) => (
              <div key={item.label} className="flex items-center justify-between border-t border-[#E7E7E4] py-2.5">
                <div className="flex items-center gap-2.5">
                  <span className="h-2.5 w-2.5 rounded-[3px]" style={{ background: SHADES[i % SHADES.length] }} />
                  <span className="text-[13px] text-[#52525B]">{item.label}</span>
                </div>
                <span className="text-[13px] font-semibold tabular-nums">{item.value}%</span>
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Activité : télémétrie live + santé */}
      <div className="dj-split mb-4">
        <LiveTelemetry />
        <HealthGauge />
      </div>

      {/* Activité : carte de chaleur + flux récent */}
      <div className="dj-split mb-4">
        <div className={`${card} p-6`}>
          <CardHead
            icon={FiGrid}
            title="Rythme d'activité"
            sub="Événements par heure sur les 7 derniers jours"
            right={
              <div className="flex items-center gap-2 pt-1 text-[11px] text-[#71717A]">
                Calme
                <span className="flex gap-0.5">
                  {['#F1F1EE', '#D4D4D0', '#8A8A8E', '#111111'].map((c) => (
                    <span key={c} className="h-2.5 w-4 rounded-[3px]" style={{ background: c }} />
                  ))}
                </span>
                Intense
              </div>
            }
          />
          <HeatmapChart />
          <div className="mt-3 grid grid-cols-3 gap-3 border-t border-[#E7E7E4] pt-4">
            {[
              { l: 'Pic d’activité', v: 'Mar · 10 h – 11 h' },
              { l: 'Creux', v: 'Dim · 3 h – 5 h' },
              { l: 'Heures les plus chargées', v: '9 h – 16 h' },
            ].map((m) => (
              <div key={m.l}>
                <div className="text-[11px] text-[#A1A1AA]">{m.l}</div>
                <div className="mt-0.5 text-[13px] font-semibold text-[#111]">{m.v}</div>
              </div>
            ))}
          </div>
        </div>

        <div className={`${card} flex flex-col p-6`}>
          <CardHead
            icon={FiClock}
            title="Activité récente"
            sub="Dernières actions sur la plateforme"
            right={
              <button
                className="flex cursor-pointer items-center gap-1 rounded-lg border border-[#E7E7E4] bg-white px-2.5 py-1 text-[12px] font-medium text-[#52525B] transition-colors hover:border-[#CFCFCA] hover:text-[#111]"
                onClick={() => onNotify('Voir toutes les activités', 'blue')}
              >
                Voir tout <FiArrowUpRight size={12} />
              </button>
            }
          />
          <div className="relative flex flex-col [&_strong]:font-semibold [&_strong]:text-[#111]">
            <span className="absolute bottom-4 left-[13.5px] top-4 w-px bg-[#E7E7E4]" aria-hidden />
            {recentActivity.map((a) => {
              const Icon = a.icon || FiActivity;
              return (
                <div key={a.id} className="relative flex items-start gap-3 py-2.5">
                  <IconBox icon={Icon} size={13} dark={a.dot === '#f85149'} />
                  <div className="min-w-0 flex-1">
                    <div className="text-[13px] leading-relaxed text-[#52525B]">{a.text}</div>
                    <div className="mt-0.5 text-[11px] text-[#A1A1AA]">{a.time}</div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* Clients à risque */}
      <div className={`${card} p-6`}>
        <CardHead
          icon={FiAlertCircle}
          title="Clients à risque"
          sub="À traiter en priorité"
          right={
            <div className="flex items-center gap-2">
              <span className="rounded-full bg-[#111] px-2.5 py-1 text-[11px] font-medium text-white">{riskClients.length} alertes</span>
              <button
                className="h-8 cursor-pointer rounded-lg border border-[#E7E7E4] bg-white px-3 text-[12px] font-medium text-[#111] transition-all duration-200 hover:border-[#111]"
                onClick={() => onNotify('Voir tous les risques', 'amber')}
              >
                Gérer les alertes
              </button>
            </div>
          }
        />
        <div className="dj-risk">
          {riskClients.map((c) => (
            <div key={c.id} className="flex flex-col gap-3 rounded-xl border border-[#E7E7E4] p-4 transition-colors hover:border-[#CFCFCA]">
              <div className="flex items-center justify-between gap-2">
                <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full border border-[#E7E7E4] bg-[#F4F4F5] text-[12px] font-semibold text-[#52525B]">
                  {c.name.split(' ').map((w) => w[0]).join('').slice(0, 2)}
                </span>
                <StatusBadge status={c.status} />
              </div>
              <div className="min-w-0">
                <div className="truncate text-[13px] font-semibold text-[#111]">{c.name}</div>
                <div className="truncate text-[12px] text-[#71717A]">{c.school}</div>
              </div>
              {c.alert && (
                <div className="flex items-center gap-1.5 border-t border-[#E7E7E4] pt-3 text-[11px] text-[#71717A]">
                  <FiAlertCircle size={11} />
                  {c.alert}
                </div>
              )}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}