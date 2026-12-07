export const metadata = { title: "maxxer" };

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="fr">
      <body style={{ fontFamily: "system-ui", maxWidth: 420, margin: "4rem auto", padding: "0 1rem" }}>
        {children}
      </body>
    </html>
  );
}
