import { useHotkeys } from '../hotkeys';
import type { SeasonEndSummary } from '../types';

interface Props {
  summary: SeasonEndSummary;
  onNewRun: () => void;
  onMenu: () => void;
}

export function SeasonEnd({ summary, onNewRun, onMenu }: Props) {
  useHotkeys([], onNewRun);

  const accent =
    summary.kind === 'promoted'
      ? 'var(--green)'
      : summary.kind === 'fired'
        ? 'var(--danger)'
        : 'var(--amber)';

  return (
    <div className="rf-col" style={{ maxWidth: 580, gap: 16 }}>
      <div
        style={{
          border: `1px solid ${accent}`,
          background: 'oklch(0.195 0.013 150)',
          padding: 18,
        }}
      >
        <div style={{ fontSize: 19, fontWeight: 700, color: accent }}>{summary.title}</div>
        <div
          style={{
            fontSize: 13.5,
            lineHeight: 1.65,
            color: 'oklch(0.86 0.012 140)',
            marginTop: 8,
            textWrap: 'pretty',
          }}
        >
          {summary.body}
        </div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 16 }} className="rf-divider">
          {summary.stats.map((stat) => (
            <div className="rf-col" key={stat.label} style={{ gap: 3 }}>
              <span className="rf-metric-label">{stat.label}</span>
              <span style={{ fontSize: 15, fontWeight: 600 }}>{stat.value}</span>
            </div>
          ))}
        </div>
      </div>

      <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
        <button
          className="rf-primary rf-sm"
          onClick={onNewRun}
          type="button"
          style={{ fontSize: 13, padding: '11px 18px' }}
        >
          NEW CAMPAIGN
        </button>
        <button className="rf-outline" onClick={onMenu} type="button" style={{ fontSize: 12.5, padding: '11px 16px' }}>
          main menu
        </button>
      </div>
    </div>
  );
}
