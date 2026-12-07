import path from "node:path";
import type { NextConfig } from "next";

const config: NextConfig = {
  // Le schéma du relevé vit à la racine du dépôt (AD-2).
  turbopack: { root: path.join(process.cwd(), "..") },
  serverExternalPackages: ["@electric-sql/pglite", "pg"],
};

export default config;
