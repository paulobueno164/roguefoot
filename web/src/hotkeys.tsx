// Teclado no estilo terminal: 1–9 acionam o n-ésimo item da lista visível e
// Enter confirma a ação primária da tela. Cada tela registra os seus atalhos.
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  type ReactNode,
} from 'react';

type Handler = () => void;

interface HotkeyBinding {
  keys: Handler[];
  enter?: Handler;
}

const HotkeyContext = createContext<(binding: HotkeyBinding) => void>(() => {});

export function HotkeyProvider({ children }: { children: ReactNode }) {
  const binding = useRef<HotkeyBinding>({ keys: [] });

  const register = useCallback((next: HotkeyBinding) => {
    binding.current = next;
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      const target = event.target as HTMLElement | null;
      if (target && /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)) return;

      if (event.key === 'Enter') {
        const enter = binding.current.enter;
        if (enter) {
          event.preventDefault();
          enter();
        }
        return;
      }
      const n = Number.parseInt(event.key, 10);
      const handler = binding.current.keys[n - 1];
      if (n >= 1 && n <= 9 && handler) {
        event.preventDefault();
        handler();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  return <HotkeyContext.Provider value={register}>{children}</HotkeyContext.Provider>;
}

/**
 * Registra os atalhos da tela ativa. `keys` é a lista na ordem em que aparece
 * na interface; `enter` é a ação primária.
 */
export function useHotkeys(keys: Handler[], enter?: Handler): void {
  const register = useContext(HotkeyContext);
  // Sem lista de dependências: a cada render a tela reafirma os seus atalhos.
  useEffect(() => {
    register({ keys, enter });
  });
}

/** Numera as ações de uma lista (o badge `[n]` dos botões). */
export function useNumbered<T extends { onPick: Handler }>(items: T[], enter?: Handler) {
  const numbered = useMemo(() => items.map((item, i) => ({ ...item, n: i + 1 })), [items]);
  useHotkeys(
    items.map((item) => item.onPick),
    enter,
  );
  return numbered;
}
