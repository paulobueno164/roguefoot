import { Dots } from '../components/Dots';
import {
  ATTRIBUTES,
  COST_ATTRIBUTE_UPGRADE,
  COST_SKILL_UPGRADE,
  GameEngine,
  MAX_STAT_CAP,
  SKILLS,
  xpCost,
} from '../engine';
import { useHotkeys } from '../hotkeys';
import type { StatKind } from '../types';

interface Props {
  engine: GameEngine;
  message: string;
  onTrain: (kind: StatKind, key: string, label: string) => void;
  onBack: () => void;
}

export function Training({ engine, message, onTrain, onBack }: Props) {
  useHotkeys([], onBack);
  const run = engine.run;
  if (!run) return null;
  const xp = run.experience.current_xp;

  const rows = [
    ...ATTRIBUTES.map(([key, label]) => ({
      kind: 'attributes' as StatKind,
      key,
      label,
      value: run.attributes[key],
    })),
    ...SKILLS.map(([key, label]) => ({
      kind: 'skills' as StatKind,
      key,
      label,
      value: run.skills[key],
    })),
  ];

  return (
    <div className="rf-col" style={{ gap: 16, maxWidth: 640 }}>
      <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'baseline', gap: '6px 14px' }}>
        <span className="rf-title">Training ground</span>
        <span style={{ flex: '1 1 20px' }} />
        <span style={{ fontSize: 13, fontWeight: 600, color: 'var(--amber)' }}>
          {xp} XP available
        </span>
      </div>

      <div className="rf-note">
        XP cost scales per rank: attributes {COST_ATTRIBUTE_UPGRADE} × target level, skills{' '}
        {COST_SKILL_UPGRADE} × target level.
      </div>

      {rows.map((row) => {
        const cost = xpCost(row.kind, row.value);
        const maxed = row.value >= MAX_STAT_CAP;
        const affordable = !maxed && xp >= cost;
        return (
          <div className="rf-stat-row" key={`${row.kind}.${row.key}`}>
            <span className="rf-stat-name">{row.label}</span>
            <Dots value={row.value} />
            <span style={{ flex: 1 }} />
            <button
              className="rf-train-btn"
              disabled={!affordable}
              onClick={() => onTrain(row.kind, row.key, row.label)}
              type="button"
            >
              {maxed ? 'MAX' : `+1 · ${cost} XP`}
            </button>
          </div>
        );
      })}

      <div style={{ fontSize: 12, color: 'oklch(0.66 0.012 145)', minHeight: 18 }}>{message}</div>

      <button className="rf-outline" onClick={onBack} type="button" style={{ alignSelf: 'flex-start' }}>
        ← league hub
      </button>
    </div>
  );
}
