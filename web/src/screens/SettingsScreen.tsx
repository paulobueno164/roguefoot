import { GameEngine } from '../engine';
import { useHotkeys } from '../hotkeys';

interface Props {
  engine: GameEngine;
  confirmReset: boolean;
  onAskReset: () => void;
  onConfirmReset: () => void;
  onBack: () => void;
}

export function SettingsScreen({
  engine,
  confirmReset,
  onAskReset,
  onConfirmReset,
  onBack,
}: Props) {
  const rows = [
    {
      label: 'Match simulation speed',
      hint: 'Slow 1.0s · Normal 500ms · Fast 150ms · Instant 15ms per minute',
      value: engine.settings.speed as string,
      onPick: () => engine.cycleSpeed(),
    },
    {
      label: 'Dice breakdown',
      hint: 'off = pure narrative · short = pools and TN · full = every modifier',
      value: engine.settings.dice as string,
      onPick: () => engine.cycleDice(),
    },
    {
      label: confirmReset ? 'Click again to wipe career data' : 'Reset career data',
      hint: 'Deletes the saved run, achievements and career record',
      value: confirmReset ? 'CONFIRM' : 'reset',
      onPick: confirmReset ? onConfirmReset : onAskReset,
    },
  ];

  useHotkeys(
    rows.map((row) => row.onPick),
    onBack,
  );

  return (
    <div className="rf-col" style={{ maxWidth: 600, gap: 14 }}>
      <span className="rf-title">⚙ Settings</span>

      <div className="rf-col" style={{ gap: 9 }}>
        {rows.map((row) => (
          <button className="rf-btn" key={row.label} onClick={row.onPick} type="button">
            <span className="rf-col" style={{ gap: 3 }}>
              <span style={{ fontSize: 13.5, fontWeight: 600 }}>{row.label}</span>
              <span className="rf-hint">{row.hint}</span>
            </span>
            <span style={{ flex: 1 }} />
            <span
              style={{
                fontSize: 12,
                fontWeight: 600,
                color: row.value === 'CONFIRM' ? 'var(--danger)' : 'var(--amber)',
              }}
            >
              {row.value}
            </span>
          </button>
        ))}
      </div>

      <button className="rf-outline" onClick={onBack} type="button" style={{ alignSelf: 'flex-start' }}>
        ← back
      </button>
    </div>
  );
}
