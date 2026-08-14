import { useHotkeys } from '../hotkeys';
import type { FullTimeSummary } from '../types';

interface Props {
  summary: FullTimeSummary;
  onContinue: () => void;
}

export function FullTime({ summary, onContinue }: Props) {
  useHotkeys([], onContinue);

  const resultColor =
    summary.res === 'W' ? 'var(--green)' : summary.res === 'D' ? 'var(--amber)' : 'var(--danger)';

  const metrics = [
    { label: 'MATCH RATING', value: summary.rating.toFixed(1) },
    { label: 'XP EARNED', value: `+${summary.xp}`, color: 'var(--amber)' },
    { label: 'LEAGUE POINTS', value: `+${summary.points}` },
  ];

  return (
    <div className="rf-col" style={{ maxWidth: 560, gap: 16 }}>
      <div className="rf-ft-card">
        <div className="rf-label" style={{ marginBottom: 10 }}>
          FULL TIME
        </div>
        <div className="rf-ft-score" style={{ marginBottom: 6 }}>
          {summary.score}
        </div>
        <div style={{ fontSize: 14, fontWeight: 600, color: resultColor }}>{summary.result}</div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 18 }} className="rf-divider">
          {metrics.map((metric) => (
            <div className="rf-col" key={metric.label} style={{ gap: 3 }}>
              <span className="rf-metric-label">{metric.label}</span>
              <span className="rf-metric-value" style={{ color: metric.color }}>
                {metric.value}
              </span>
            </div>
          ))}
        </div>
      </div>

      {summary.unlocks.map((achievement) => (
        <div className="rf-unlock-card" key={achievement.id}>
          <div className="rf-unlock-title">🏆 ACHIEVEMENT UNLOCKED · {achievement.name}</div>
          <div className="rf-unlock-desc">{achievement.desc}</div>
        </div>
      ))}

      <button
        className="rf-primary rf-sm"
        onClick={onContinue}
        type="button"
        style={{ alignSelf: 'flex-start', fontSize: 13, padding: '11px 18px' }}
      >
        CONTINUE →
      </button>
    </div>
  );
}
