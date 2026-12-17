import { Companion } from "../components/Companion.tsx";
import { Activity, TOOLS, ToolBar, format, points, shares } from "../components/stats.tsx";
import { DIVISIONS, activity, division, leaderboard, type Player } from "../modules/boards.ts";
import { db } from "../modules/db.ts";
import { FORMULA } from "../modules/score.ts";

export const dynamic = "force-dynamic";

const PERIODS = [
  { value: undefined, label: "Depuis le début" },
  { value: 30, label: "30 jours" },
  { value: 7, label: "7 jours" },
];
const SHARE_OF_PLAYERS = ["les 5 % du haut", "jusqu’au top 15 %", "jusqu’au top 35 %", "jusqu’au top 65 %", "les autres"];

function href(days?: number, tool?: string) {
  const query = new URLSearchParams();
  if (days) query.set("periode", String(days));
  if (tool) query.set("outil", tool);
  return `/${query.size ? `?${query}` : ""}#classement`;
}

export default async function Home({ searchParams }: { searchParams: Promise<{ periode?: string; outil?: string }> }) {
  const search = await searchParams;
  // Seules les valeurs proposées sont retenues.
  const days = PERIODS.find((p) => String(p.value) === search.periode)?.value;
  const tool = search.outil && search.outil in TOOLS ? search.outil : undefined;

  const base = await db();
  const global = await leaderboard(base);
  const shown = days || tool ? await leaderboard(base, { days, tool }) : global;
  const series = await activity(base, 14, tool);
  const max = Math.max(1, ...[...series.values()].flat());

  // La division se gagne au classement général, quel que soit le filtre.
  const ranked = global.filter((p) => !p.open);
  const tier = (pseudo: string) => {
    const index = ranked.findIndex((p) => p.pseudo === pseudo);
    return index < 0 ? "Bronze" : division(index, ranked.length);
  };
  const players = shown.filter((p) => !p.open);
  const open = shown.filter((p) => p.open);
  const [leader, second] = players;
  const quiet = Array<number>(14).fill(0);

  const row = (p: Player, rank: number | null, above?: Player) => (
    <li key={p.pseudo}>
      <a href={`/joueur/${p.pseudo}`}>
        <span className="rank">{rank ?? "–"}</span>
        <span className="falcon" style={{ viewTransitionName: `falcon-${p.pseudo}` }}>
          <Companion division={tier(p.pseudo)} />
        </span>
        <span className="who">
          <strong>{p.pseudo}</strong>
          <small>{tier(p.pseudo)}</small>
        </span>
        <span className="mix">
          {p.tools.length > 0 && <ToolBar tools={p.tools} />}
          <small>{shares(p.tools)[0]?.name}</small>
        </span>
        <span className="recent">
          <Activity days={series.get(p.pseudo) ?? quiet} max={max} />
        </span>
        <span className="messages">
          <strong>{format(p.messages)}</strong>
          <small>messages</small>
        </span>
        <span className="score">
          <strong>{format(p.tokens)}</strong>
          <small>{above ? `à ${points(above.tokens - p.tokens)}` : "points"}</small>
        </span>
      </a>
    </li>
  );

  return (
    <main>
      <section className="intro">
        <h1>Qui pilote le mieux son IA ?</h1>
        <div>
          <p>Le classement des devs qui codent avec Claude Code, Codex, Antigravity ou Cursor.</p>
          <p className="actions">
            <a className="button" href="#fonctionnement">Rejoindre</a>
            <a className="button quiet" href="#confidentialite">Voir ce qui est envoyé</a>
          </p>
        </div>
      </section>

      {leader && (
        <section className="leader" aria-label="En tête">
          <span className="falcon">
            <Companion division={tier(leader.pseudo)} />
          </span>
          <div>
            <p className="caption">En tête{tool ? ` sur ${TOOLS[tool]}` : ""}</p>
            <h2>
              <a href={`/joueur/${leader.pseudo}`}>{leader.pseudo}</a>
            </h2>
            <p className="total">{points(leader.tokens)}</p>
            {second && <p className="caption">{points(leader.tokens - second.tokens)} d’avance sur {second.pseudo}</p>}
          </div>
          <div>
            <p className="caption">14 derniers jours</p>
            <Activity days={series.get(leader.pseudo) ?? quiet} max={Math.max(1, ...(series.get(leader.pseudo) ?? quiet))} large />
            <ul className="legend">
              {shares(leader.tools).map((t) => (
                <li key={t.tool} className={`tool-${t.tool}`}>
                  {t.name} <b>{t.label}</b>
                </li>
              ))}
            </ul>
          </div>
        </section>
      )}

      <section id="classement">
        <h2>Classement</h2>
        <div className="filters">
          <nav aria-label="Période">
            {PERIODS.map((p) => (
              <a key={p.label} href={href(p.value, tool)} aria-current={p.value === days ? "true" : undefined}>
                {p.label}
              </a>
            ))}
          </nav>
          <nav aria-label="Outil">
            <a href={href(days)} aria-current={tool ? undefined : "true"}>Tous les outils</a>
            {Object.entries(TOOLS).map(([key, name]) => (
              <a key={key} href={href(days, key)} aria-current={tool === key ? "true" : undefined}>
                {name}
              </a>
            ))}
          </nav>
        </div>
        {players.length === 0 ? (
          <p className="empty">
            {days || tool ? "Personne sur cette sélection." : "Personne encore. La première place est libre."}{" "}
            <a href={days || tool ? "/#classement" : "#fonctionnement"}>{days || tool ? "Tout afficher" : "La prendre"}</a>
          </p>
        ) : (
          <ol className="table">{players.slice(0, 100).map((p, i) => row(p, i + 1, players[i - 1]))}</ol>
        )}
        {open.length > 0 && (
          <>
            <h3>En vérification</h3>
            <p className="hint">Chiffres inhabituels : visibles, mais hors classement tant qu’ils ne sont pas vérifiés.</p>
            <ol className="table">{open.slice(0, 20).map((p) => row(p, null))}</ol>
          </>
        )}
      </section>

      <section>
        <h2>Cinq divisions</h2>
        <p className="hint">Ton faucon change avec ta place au classement général.</p>
        <ul className="divisions">
          {DIVISIONS.map((d, i) => (
            <li key={d}>
              <Companion division={d} />
              <strong>{d}</strong>
              <small>{SHARE_OF_PLAYERS[i]}</small>
            </li>
          ))}
        </ul>
      </section>

      <section id="fonctionnement">
        <h2>Comment ça marche</h2>
        <p className="hint">Pour l’instant sur invitation, avec le programme compilé depuis le code source.</p>
        <ol className="steps">
          <li>
            <h3>Regarde</h3>
            <p>Le programme lit les compteurs de tes outils et te montre exactement ce qui partirait.</p>
            <code>maxxer inspect</code>
          </li>
          <li>
            <h3>Connecte</h3>
            <p>Lance la connexion, puis valide le code affiché une fois connecté avec GitHub.</p>
            <code>maxxer login</code>
          </li>
          <li>
            <h3>Envoie</h3>
            <p>Une fois, ou toutes les heures avec la synchro automatique.</p>
            <code>maxxer sync</code>
          </li>
        </ol>
        <div className="rule">
          <h3>Le score récompense celui qui pilote</h3>
          <p>
            Chaque message que tu écris débloque {format(FORMULA.quota)} tokens comptés en entier. Au-delà, ils comptent
            pour un dixième. Un agent laissé seul toute la nuit rapporte peu.
          </p>
        </div>
      </section>

      <section id="confidentialite">
        <h2>Confidentialité</h2>
        <div className="privacy">
          <div>
            <h3>Ce qui part</h3>
            <ul>
              <li>Des compteurs de tokens et de messages</li>
              <li>Les noms des modèles et des outils</li>
              <li>Les heures d’activité, regroupées</li>
              <li>Des empreintes illisibles, contre les doublons</li>
            </ul>
          </div>
          <div>
            <h3>Ce qui ne part jamais</h3>
            <ul>
              <li>Tes prompts et les réponses</li>
              <li>Ton code</li>
              <li>Les chemins de tes fichiers</li>
              <li>Ton adresse e-mail</li>
            </ul>
          </div>
        </div>
        <p className="hint">
          Codex, Antigravity et Cursor sont expérimentaux. Cursor est désactivé par défaut : il faut lire ton jeton de
          session, envoyé à cursor.com seulement (<code>maxxer cursor on</code>).
        </p>
      </section>
    </main>
  );
}
