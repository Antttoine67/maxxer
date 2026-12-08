import type { ToolPoints } from "../modules/boards.ts";
import { Companion, type Division } from "./Companion.tsx";
import { Holo } from "./Holo.tsx";

const compact = new Intl.NumberFormat("fr-FR", { notation: "compact", maximumFractionDigits: 1 });
export const format = (n: number) => compact.format(n);

const TOOL_NAMES: Record<string, string> = {
  claude_code: "Claude Code",
  codex: "Codex",
  antigravity: "Antigravity",
  cursor: "Cursor",
};
export const toolName = (tool: string) => TOOL_NAMES[tool] ?? tool;

/** Part de chaque outil, en pourcentage entier ; « <1 » plutôt que zéro. */
export function shares(tools: ToolPoints[]) {
  const total = tools.reduce((sum, t) => sum + t.tokens, 0);
  return tools.map((t) => {
    const percent = (100 * t.tokens) / total;
    return { ...t, percent, label: percent < 1 ? "<1 %" : `${Math.round(percent)} %` };
  });
}

export function ToolBar({ tools }: { tools: ToolPoints[] }) {
  return (
    <div className="toolbar" aria-hidden="true">
      {shares(tools).map((t) => (
        <span key={t.tool} className={`tool-${t.tool}`} style={{ flexGrow: t.percent }} />
      ))}
    </div>
  );
}

export function PlayerCard(props: {
  pseudo: string;
  division: Division;
  rank?: number;
  tokens?: number;
  messages?: number;
  tools?: ToolPoints[];
}) {
  const { pseudo, division, rank, tokens, messages, tools = [] } = props;
  return (
    <Holo className={`card ${division}`}>
      <div className="face">
        <div className="card-top">
          <span>{rank === undefined ? "Non classé" : `Carte #${String(rank).padStart(3, "0")}`}</span>
          <span className="tier-name">
            ◆ {division}
            {rank !== undefined && ` #${rank}`}
          </span>
        </div>
        <h3>{pseudo}</h3>
        <div className="art">
          <Companion division={division} />
        </div>
        <dl>
          <div>
            <dt>Score</dt>
            <dd>{tokens === undefined ? "?" : format(tokens)}</dd>
          </div>
          <div>
            <dt>Messages</dt>
            <dd>{messages === undefined ? "?" : format(messages)}</dd>
          </div>
        </dl>
        {tools.length > 0 && (
          <div className="mix">
            <ToolBar tools={tools} />
            <ul className="legend">
              {shares(tools).map((t) => (
                <li key={t.tool} className={`tool-${t.tool}`}>
                  {toolName(t.tool)} {t.label}
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </Holo>
  );
}
