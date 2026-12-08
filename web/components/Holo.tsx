"use client";

// Carte holographique qui suit la souris (direction artistique du brainstorm).
export function Holo({ className, children }: { className: string; children: React.ReactNode }) {
  return (
    <article
      className={`holo ${className}`}
      onPointerMove={(event) => {
        if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
        const card = event.currentTarget;
        const box = card.getBoundingClientRect();
        const x = (event.clientX - box.left) / box.width;
        const y = (event.clientY - box.top) / box.height;
        card.style.setProperty("--mx", `${x * 100}%`);
        card.style.setProperty("--my", `${y * 100}%`);
        card.style.setProperty("--ry", `${(x - 0.5) * 14}deg`);
        card.style.setProperty("--rx", `${(0.5 - y) * 14}deg`);
      }}
      onPointerLeave={(event) => {
        event.currentTarget.style.setProperty("--rx", "0deg");
        event.currentTarget.style.setProperty("--ry", "0deg");
      }}
    >
      {children}
    </article>
  );
}
