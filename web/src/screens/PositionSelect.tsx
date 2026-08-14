import { ListButton } from '../components/ListButton';
import { POSITIONS } from '../engine';
import { useNumbered } from '../hotkeys';
import type { PositionKey } from '../types';

interface Props {
  onPick: (position: PositionKey) => void;
  onBack: () => void;
}

export function PositionSelect({ onPick, onBack }: Props) {
  const items = POSITIONS.map((position) => ({
    label: position.name,
    sub: position.desc,
    code: position.code,
    onPick: () => onPick(position.key),
  }));
  const numbered = useNumbered(items);

  return (
    <div className="rf-col" style={{ gap: 16, maxWidth: 680 }}>
      <div>
        <div className="rf-title" style={{ marginBottom: 4 }}>
          Character creation · choose position
        </div>
        <div className="rf-sub">
          Your archetype decides which match scenarios the director can draw.
        </div>
      </div>

      <div className="rf-col" style={{ gap: 9 }}>
        {numbered.map((item) => (
          <ListButton key={item.code} {...item} />
        ))}
      </div>

      <button className="rf-back-link" onClick={onBack} type="button">
        ← back to main menu
      </button>
    </div>
  );
}
