// Les chiffres tels que le site les montre : nombres, outils, activité.
import type { ToolPoints } from "../modules/boards.ts";

const compact = new Intl.NumberFormat("fr-FR", { notation: "compact", maximumFractionDigits: 1 });
export const format = (n: number) => compact.format(n);
/** « 1 point », « 12 k points ». */
export const points = (n: number) => `${compact.format(n)} ${n < 2 ? "point" : "points"}`;

export const TOOLS: Record<string, string> = {
  claude_code: "Claude Code",
  codex: "Codex",
  antigravity: "Antigravity",
  cursor: "Cursor",
};

/** Part de chaque outil, en pourcentage entier ; « <1 » plutôt que zéro. */
export function shares(tools: ToolPoints[]) {
  const total = tools.reduce((sum, t) => sum + t.tokens, 0);
  return tools.map((t) => {
    const percent = (100 * t.tokens) / total;
    return { ...t, name: TOOLS[t.tool] ?? t.tool, percent, label: percent < 1 ? "<1 %" : `${Math.round(percent)} %` };
  });
}

export function ToolBar({ tools }: { tools: ToolPoints[] }) {
  const parts = shares(tools);
  const text = parts.map((t) => `${t.name} ${t.label}`).join(", ");
  return (
    <span className="toolbar" role="img" aria-label={text} title={text}>
      {parts.map((t) => (
        <span key={t.tool} className={`tool-${t.tool}`} style={{ flexGrow: t.percent }} />
      ))}
    </span>
  );
}

/** Une barre par jour. `max` commun à tous les joueurs : les hauteurs se comparent. */
export function Activity({ days, max, large }: { days: number[]; max: number; large?: boolean }) {
  const active = days.filter((d) => d > 0).length;
  const label = `${active} ${active < 2 ? "jour actif" : "jours actifs"} sur ${days.length}`;
  return (
    <span className={large ? "activity large" : "activity"} role="img" aria-label={label} title={label}>
      {days.map((d, i) => (
        // La racine garde visibles les petits jours à côté d'un très gros.
        <span key={i} style={{ height: d ? `${Math.max(12, 100 * Math.sqrt(d / max))}%` : undefined }} />
      ))}
    </span>
  );
}
