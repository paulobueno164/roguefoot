import { Dots } from '../components/Dots';
import {
  ATTRIBUTES,
  ATTRIBUTE_BASE_VALUE,
  GameEngine,
  MAX_STAT_CAP,
  SKILLS,
  SKILL_BASE_VALUE,
  costNext,
  positionOf,
  statBag,
} from '../engine';
import { useHotkeys } from '../hotkeys';
import type { StatKind } from '../types';

interface Props {
  engine: GameEngine;
  onStart: () => void;
  onBackToPositions: () => void;
}

interface Row {
  key: string;
  kind: StatKind;
  label: string;
  value: number;
  base: number;
}

export function StatsDraft({ engine, onStart, onBackToPositions }: Props) {
  const draft = engine.draft;
  useHotkeys([], onStart);
  if (!draft) return null;

  const rowsOf = (kind: StatKind): Row[] =>
    (kind === 'attributes' ? ATTRIBUTES : SKILLS).map(([key, label]) => ({
      key,
      kind,
      label,
      value: statBag(draft[kind])[key],
      base: kind === 'attributes' ? ATTRIBUTE_BASE_VALUE : SKILL_BASE_VALUE,
    }));

  const renderRow = (row: Row) => {
    const cost = costNext(row.value, row.base);
    const canIncrease = row.value < MAX_STAT_CAP && cost <= draft.left;
    const canDecrease = row.value > row.base;
    return (
      <div className="rf-stat-row" key={`${row.kind}.${row.key}`}>
        <span className="rf-stat-name">{row.label}</span>
        <Dots value={row.value} />
        <span className="rf-note">
          {row.value >= MAX_STAT_CAP ? 'MAX' : `+1 = ${cost} pt${cost > 1 ? 's' : ''}`}
        </span>
        <span style={{ flex: 1 }} />
        <button
          className="rf-step"
          disabled={!canDecrease}
          onClick={() => engine.bump(row.kind, row.key, -1)}
          type="button"
          aria-label={`remove point from ${row.label}`}
        >
          −
        </button>
        <button
          className="rf-step"
          disabled={!canIncrease}
          onClick={() => engine.bump(row.kind, row.key, 1)}
          type="button"
          aria-label={`add point to ${row.label}`}
        >
          +
        </button>
      </div>
    );
  };

  return (
    <div className="rf-col" style={{ gap: 18, maxWidth: 640 }}>
      <div
        style={{
          display: 'flex',
          flexWrap: 'wrap',
          alignItems: 'baseline',
          gap: '6px 14px',
        }}
      >
        <span className="rf-title">Attributes &amp; skills</span>
        <span className="rf-sub">{positionOf(draft.position).name}</span>
        <span style={{ flex: '1 1 20px' }} />
        <span style={{ fontSize: 13, fontWeight: 600, color: 'var(--amber)' }}>
          {draft.left} / {draft.pool} points left
        </span>
      </div>

      <div className="rf-note">
        Diminishing returns: the Nth point in a stat costs N. Untrained skills (0) roll at +1
        difficulty.
      </div>

      <div>
        <div className="rf-label" style={{ marginBottom: 4 }}>
          ATTRIBUTES · BASE 1
        </div>
        {rowsOf('attributes').map(renderRow)}
      </div>

      <div>
        <div className="rf-label" style={{ marginBottom: 4 }}>
          SKILLS · BASE 0
        </div>
        {rowsOf('skills').map(renderRow)}
      </div>

      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10, alignItems: 'center' }}>
        <button className="rf-primary" onClick={onStart} type="button">
          SIGN CONTRACT &amp; START →
        </button>
        <button className="rf-outline" onClick={() => engine.resetDraft()} type="button">
          reset points
        </button>
        <button className="rf-text-btn" onClick={onBackToPositions} type="button">
          ← change position
        </button>
      </div>
    </div>
  );
}
