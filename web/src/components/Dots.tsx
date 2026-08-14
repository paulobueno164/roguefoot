import { MAX_STAT_CAP } from '../engine';

/** ●●●○○ — o medidor de 5 pontos usado em criação, hub e treino. */
export function Dots({ value, size = 14 }: { value: number; size?: number }) {
  return (
    <span className="rf-dots" style={{ fontSize: size }}>
      <span className="rf-dots-on">{'●'.repeat(value)}</span>
      <span className="rf-dots-off">{'○'.repeat(Math.max(0, MAX_STAT_CAP - value))}</span>
    </span>
  );
}
