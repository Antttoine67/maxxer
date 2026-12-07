// Le compagnon : un faucon à facettes, une forme par division.
import { DIVISIONS } from "../modules/boards.ts";

export type Division = (typeof DIVISIONS)[number];

const SKINS: Record<Division, { light: string; dark: string; level: number }> = {
  Bronze: { light: "#d99a73", dark: "#9c5f3f", level: 0 },
  Argent: { light: "#c3cbdd", dark: "#7b86a3", level: 1 },
  Or: { light: "#e8c268", dark: "#a9802a", level: 2 },
  Platine: { light: "#86d3c1", dark: "#3d8d7d", level: 3 },
  Diamant: { light: "#a9a0ff", dark: "#5e53c9", level: 4 },
};

// Plumes d'une aile gauche, de la plus haute à la plus basse.
const FEATHERS = ["66,92 8,30 58,112", "62,104 6,62 60,122", "62,116 10,94 66,132", "66,126 22,122 74,142", "72,136 40,146 84,150"];
const WINGS = [0, 0, 2, 4, 5];

/** Une moitié du dessin, reflétée à droite dans la teinte sombre pour le relief. */
function Half({ level, color, shade }: { level: number; color: string; shade: string }) {
  return (
    <g strokeLinejoin="round">
      {FEATHERS.slice(0, WINGS[level]).map((points, i) => (
        <polygon key={points} points={points} fill={i % 2 ? shade : color} />
      ))}
      {level >= 1 && <polygon points="100,62 74,28 78,70" fill={color} />}
      <polygon points="100,56 68,72 62,108 100,98" fill={color} />
      <polygon points="62,108 76,138 100,162 100,98" fill={shade} />
      <polygon points="68,86 94,98 76,102" fill="#14122a" />
      <polygon points="77,91 90,97 80,99" fill="#fff" />
      <polygon points="100,106 87,120 100,146" fill="#f4f2ff" />
    </g>
  );
}

export function Companion({ division }: { division: Division }) {
  const { light, dark, level } = SKINS[division];
  return (
    <svg viewBox="0 0 200 180" role="img" aria-label={`Faucon, forme ${division}`}>
      {level >= 4 && (
        <g fill="none" stroke={light} strokeWidth="2">
          <polygon points="100,6 172,48 172,132 100,174 28,132 28,48" opacity="0.45" />
          <polygon points="100,10 112,30 100,50 88,30" fill="#dff6ff" stroke="none" />
        </g>
      )}
      <Half level={level} color={light} shade={dark} />
      <g transform="translate(200 0) scale(-1 1)">
        <Half level={level} color={dark} shade={light} />
      </g>
    </svg>
  );
}
