import { ListButton } from '../components/ListButton';
import { GameEngine, average, positionOf, round1, MATCHES_PER_SEASON, ACHIEVEMENTS } from '../engine';
import { useNumbered } from '../hotkeys';

interface Props {
  engine: GameEngine;
  onContinue: () => void;
  onNewRun: () => void;
  onTrophy: () => void;
  onSettings: () => void;
}

export function MainMenu({ engine, onContinue, onNewRun, onTrophy, onSettings }: Props) {
  const run = engine.run;
  const season = run?.season;
  const saveLine = run
    ? `${positionOf(run.position).name} · match ${season!.current_match_day + 1}/${MATCHES_PER_SEASON} · ${season!.team_points} pts · avg ${
        season!.player_ratings_history.length
          ? round1(average(season!.player_ratings_history)).toFixed(1)
          : '—'
      }`
    : '';

  const items = [
    ...(run ? [{ label: 'Continue campaign', sub: saveLine, onPick: onContinue }] : []),
    {
      label: run ? 'Start new campaign' : 'New campaign',
      sub: `Draft a footballer · ${engine.startingPool} creation points`,
      onPick: onNewRun,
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
  ];

  const numbered = useNumbered(items, items[0].onPick);

  return (
    <div className="rf-col" style={{ gap: 20, maxWidth: 620 }}>
      <div style={{ fontSize: 12.5, lineHeight: 1.7, color: 'var(--text-dim)' }}>
        Create a footballer, survive five fixtures, hit 10 points and win promotion.
        <br />
        Contested d10 pools decide every choice.
        <span className="rf-cursor">▌</span>
      </div>

      {run ? (
        <div className="rf-save-card">
          <div className="rf-label" style={{ color: 'var(--green)', marginBottom: 5 }}>
            SAVED RUN FOUND
          </div>
          <div style={{ fontSize: 13, color: 'oklch(0.88 0.01 140)' }}>{saveLine}</div>
        </div>
      ) : null}

      <div className="rf-col" style={{ gap: 9 }}>
        {numbered.map((item) => (
          <ListButton key={item.label} {...item} />
        ))}
      </div>

      <div style={{ fontSize: 11, color: 'oklch(0.50 0.012 145)' }}>
        Number keys work everywhere · Enter confirms
      </div>
    </div>
  );
}
