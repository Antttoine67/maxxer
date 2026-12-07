// PostgreSQL via DATABASE_URL ; sinon, en développement, PGlite embarqué.
import { readdir, readFile } from "node:fs/promises";
import path from "node:path";

export interface Query {
  query<T = Record<string, any>>(sql: string, params?: unknown[]): Promise<{ rows: T[] }>;
}

export interface Db extends Query {
  transaction<T>(work: (tx: Query) => Promise<T>): Promise<T>;
}

const MIGRATIONS = path.join(process.cwd(), "..", "db", "migrations");

export async function openDb(url = process.env.DATABASE_URL, dataDir?: string): Promise<Db> {
  // Chaque migration est rejouable : on les applique toutes, dans l'ordre.
  const files = (await readdir(MIGRATIONS)).filter((f) => f.endsWith(".sql")).sort();
  const parts = await Promise.all(files.map((f) => readFile(path.join(MIGRATIONS, f), "utf8")));
  const schema = parts.join("\n");
  if (url) {
    const { default: pg } = await import("pg");
    const pool = new pg.Pool({ connectionString: url });
    // Sans écouteur, une connexion coupée au repos arrête le serveur.
    pool.on("error", (error) => console.error("base de données :", error.message));
    await pool.query(schema);
    return {
      query: (sql, params) => pool.query(sql, params) as any,
      async transaction(work) {
        const client = await pool.connect();
        try {
          await client.query("BEGIN");
          const result = await work({ query: (s, p) => client.query(s, p) as any });
          await client.query("COMMIT");
          return result;
        } catch (error) {
          await client.query("ROLLBACK");
          throw error;
        } finally {
          client.release();
        }
      },
    };
  }
  if (process.env.NODE_ENV === "production") {
    throw new Error("DATABASE_URL est obligatoire en production");
  }
  const { PGlite } = await import("@electric-sql/pglite");
  const lite = new PGlite(dataDir);
  await lite.exec(schema);
  return {
    query: (sql, params) => lite.query(sql, params as any[]) as any,
    transaction: (work) =>
      lite.transaction((tx) => work({ query: (s, p) => tx.query(s, p as any[]) as any })) as any,
  };
}

const shared = globalThis as { maxxerDb?: Promise<Db> };

export function db(): Promise<Db> {
  // Un échec n'est pas gardé en cache : la requête suivante réessaie.
  shared.maxxerDb ??= openDb(process.env.DATABASE_URL, path.join(process.cwd(), ".data")).catch((error) => {
    shared.maxxerDb = undefined;
    throw error;
  });
  return shared.maxxerDb;
}
