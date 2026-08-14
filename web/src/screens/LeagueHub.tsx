import { Dots } from '../components/Dots';
import { ListButton } from '../components/ListButton';
import {
  ACHIEVEMENTS,
  ATTRIBUTES,
  GameEngine,
  MATCHES_PER_SEASON,
  PROMOTION_POINT_TARGET,
  SKILLS,
  average,
  positionOf,
  round1,
} from '../engine';
import { useNumbered } from '../hotkeys';
import type { FixtureResult } from '../types';

interface Props {
  engine: GameEngine;
  onPlay: () => void;
  onTraining: () => void;
  onTrophy: () => void;
  onSettings: () => void;
  onMenu: () => void;
}

const PIP_CLASS: Record<FixtureResult['r'], string> = { W: 'rf-w', D: 'rf-d', L: 'rf-l' };

export function LeagueHub({ engine, onPlay, onTraining, onTrophy, onSettings, onMenu }: Props) {
  const run = engine.run;
  const played = run?.season.current_match_day ?? 0;

  const items = [
    { label: `Play match ${played + 1}`, sub: '90 minutes · 5 decision points', onPick: onPlay },
    {
      label: 'Training ground',
      sub: `${run?.experience.current_xp ?? 0} XP available`,
      onPick: onTraining,
    },
    {
      label: 'Trophy room',
      sub: `${engine.unlockedCount} of ${ACHIEVEMENTS.length} achievements unlocked`,
      onPick: onTrophy,
    },
    {
      label: 'Settings',
      sub: `Speed ${engine.settings.speed} · dice ${engine.settings.dice}`,
      onPick: onSettings,
    },
    { label: 'Save & return to main menu', sub: 'Progress is saved automatically', onPick: onMenu },
  ];
  const numbered = useNumbered(items, onPlay);

  if (!run) return null;
  const season = run.season;
  const avg = average(season.player_ratings_history);
  const avgLabel = season.player_ratings_history.length ? round1(avg).toFixed(1) : '—';

  const metrics = [
    {
      label: 'POINTS',
      value: `${season.team_points} / ${PROMOTION_POINT_TARGET}`,
      color: 'var(--green)',
    },
    {
      label: 'RECORD',
      value: `${season.team_wins}W ${season.team_draws}D ${season.team_losses}L`,
    },
    {
      label: 'AVG RATING',
      value: avgLabel,
      color: played > 0 && avg < 5.6 ? 'oklch(0.66 0.18 25)' : undefined,
    },
    { label: 'XP', value: String(run.experience.current_xp), color: 'var(--amber)' },
  ];

  const sheet = [
    ...ATTRIBUTES.map(([key, label]) => ({ label, value: run.attributes[key] })),
    ...SKILLS.map(([key, label]) => ({ label, value: run.skills[key] })),
  ];

  return (
    <div style={{ display: 'flex', flexWrap: 'wrap', gap: 20, alignItems: 'flex-start' }}>
      <div
        className="rf-col"
        style={{ flex: '1 1 380px', minWidth: 290, gap: 18 }}
      >
        <div>
          <div className="rf-title" style={{ marginBottom: 3 }}>
            League hub · match {played + 1} of {MATCHES_PER_SEASON}
          </div>
          <div className="rf-sub">
            {positionOf(run.position).name} · reach {PROMOTION_POINT_TARGET} points to win promotion,
            keep your average above 5.0 to keep the job.
          </div>
        </div>
        <div className="rf-col" style={{ gap: 9 }}>
          {numbered.map((item) => (
            <ListButton key={item.label} {...item} />
          ))}
        </div>
      </div>

      <div className="rf-col" style={{ flex: '1 1 260px', minWidth: 250, gap: 14 }}>
        <div className="rf-card">
          <div className="rf-label" style={{ marginBottom: 10 }}>
            CAMPAIGN
          </div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: '12px 10px' }}>
            {metrics.map((metric) => (
              <div className="rf-col" key={metric.label} style={{ gap: 3 }}>
                <span className="rf-metric-label">{metric.label}</span>
                <span className="rf-metric-value" style={{ color: metric.color }}>
                  {metric.value}
                </span>
              </div>
            ))}
          </div>
          <div style={{ display: 'flex', gap: 6, marginTop: 14 }}>
            {Array.from({ length: MATCHES_PER_SEASON }, (_, i) => season.results[i]).map(
              (result, i) => (
                <span
                  key={i}
                  className={`rf-pip ${result ? PIP_CLASS[result.r] : ''}`}
                  title={result ? `${result.us}–${result.them} · rating ${result.rating}` : undefined}
                >
                  {result ? result.r : '·'}
                </span>
              ),
            )}
          </div>
        </div>

        <div className="rf-card">
          <div className="rf-label" style={{ marginBottom: 10 }}>
            SQUAD SHEET
          </div>
          {sheet.map((row) => (
            <div
              key={row.label}
              style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '3px 0' }}
            >
              <span
                style={{
                  width: 88,
                  fontSize: 11.5,
                  color: 'oklch(0.68 0.012 145)',
                  flex: 'none',
                }}
              >
                {row.label}
              </span>
              <Dots value={row.value} size={13} />
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
