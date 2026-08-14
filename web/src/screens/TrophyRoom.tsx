import { ACHIEVEMENTS, GameEngine } from '../engine';
import { useHotkeys } from '../hotkeys';

interface Props {
  engine: GameEngine;
  onBack: () => void;
}

export function TrophyRoom({ engine, onBack }: Props) {
  useHotkeys([], onBack);
  const meta = engine.meta;

  return (
    <div className="rf-col" style={{ maxWidth: 640, gap: 14 }}>
      <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'baseline', gap: '6px 14px' }}>
        <span className="rf-title">🏆 Trophy room</span>
        <span style={{ flex: '1 1 20px' }} />
        <span style={{ fontSize: 12, color: 'var(--amber)' }}>
          {engine.unlockedCount} / {ACHIEVEMENTS.length} unlocked · +{engine.bonusPoints} bonus
          creation points
        </span>
      </div>

      <div className="rf-note">
        {meta.runs} runs started · {meta.seasonsWon} promotions · {meta.matchesPlayed} matches played
      </div>

      <div className="rf-col" style={{ gap: 9 }}>
        {ACHIEVEMENTS.map((achievement) => {
          const unlocked = meta.unlocked.includes(achievement.id);
          const hidden = !unlocked && achievement.secret;
          const tag = unlocked ? 'UNLOCKED' : hidden ? 'SECRET' : 'LOCKED';
          const tagClass = unlocked ? 'rf-unlocked' : hidden ? 'rf-secret' : '';
          return (
            <div
              className={`rf-ach-card${unlocked ? ' rf-on' : ''}`}
              key={achievement.id}
            >
              <div
                style={{ display: 'flex', alignItems: 'baseline', gap: 9, flexWrap: 'wrap' }}
              >
                <span className={`rf-tag ${tagClass}`}>{tag}</span>
                <span style={{ fontSize: 13, fontWeight: 600 }}>
                  {hidden ? '???' : achievement.name}
                </span>
                <span style={{ flex: '1 1 10px' }} />
                <span style={{ fontSize: 11.5, color: 'var(--amber)' }}>
                  +{achievement.pts} pts{unlocked ? ' active' : ''}
                </span>
              </div>
              <div style={{ fontSize: 11.5, color: 'var(--text-dim)', marginTop: 4 }}>
                {hidden
                  ? 'Conditions for this achievement remain shrouded in mystery...'
                  : achievement.desc}
              </div>
            </div>
          );
        })}
      </div>

      <button className="rf-outline" onClick={onBack} type="button" style={{ alignSelf: 'flex-start' }}>
        ← back
      </button>
    </div>
  );
}
