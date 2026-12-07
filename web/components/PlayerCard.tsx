import { Companion, type Division } from "./Companion.tsx";

const compact = new Intl.NumberFormat("fr-FR", { notation: "compact", maximumFractionDigits: 1 });
export const format = (n: number) => compact.format(n);

export function PlayerCard(props: {
  pseudo: string;
  division: Division;
  rank?: number;
  tokens?: number;
  messages?: number;
}) {
  const { pseudo, division, rank, tokens, messages } = props;
  return (
    <article className={`card ${division}`}>
      <div className="face">
        <div className="card-top">
          <span>{division}</span>
          {rank !== undefined && <span className="rank">{rank === 1 ? "1er" : `${rank}e`}</span>}
        </div>
        <div className="art">
          <Companion division={division} />
        </div>
        <h3>{pseudo}</h3>
        <dl>
          <div>
            <dt>Tokens</dt>
            <dd>{tokens === undefined ? "?" : format(tokens)}</dd>
          </div>
          <div>
            <dt>Messages</dt>
            <dd>{messages === undefined ? "?" : format(messages)}</dd>
          </div>
        </dl>
      </div>
    </article>
  );
}
