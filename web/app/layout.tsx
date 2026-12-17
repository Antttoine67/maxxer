import { Schibsted_Grotesk } from "next/font/google";
import "./globals.css";

const sans = Schibsted_Grotesk({ subsets: ["latin"], variable: "--sans" });

export const metadata = {
  title: "maxxer : qui pilote le mieux son IA ?",
  description: "Le classement des devs qui codent avec une IA. Seuls des chiffres quittent ta machine.",
};

export const viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  themeColor: "#ffffff",
  colorScheme: "light",
};

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="fr" className={sans.variable}>
      <body>
        <header className="top wrap">
          <a className="logo" href="/">maxxer</a>
          <nav>
            <a href="/#classement">Classement</a>
            <a href="/#fonctionnement">Comment ça marche</a>
            <a href="/#confidentialite">Confidentialité</a>
            <a href="/profil">Mon compte</a>
          </nav>
        </header>
        <div className="wrap">{children}</div>
      </body>
    </html>
  );
}
