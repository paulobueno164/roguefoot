import type { ReactNode } from 'react';

interface Props {
  n: number;
  label: ReactNode;
  sub?: ReactNode;
  code?: string;
  onPick: () => void;
}

/** Botão de lista — o padrão reutilizado em menu, posições, hub, ações e settings. */
export function ListButton({ n, label, sub, code, onPick }: Props) {
  return (
    <button className="rf-btn" onClick={onPick} type="button">
      <span className="rf-key">{n}</span>
      {code ? <span className="rf-pos-code">{code}</span> : null}
      <span className="rf-col" style={{ gap: 2 }}>
        <span className="rf-btn-label">{label}</span>
        {sub ? <span className="rf-btn-sub">{sub}</span> : null}
      </span>
    </button>
  );
}
