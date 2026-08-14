import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from 'react';

import { Header } from './components/Header';
import { ACHIEVEMENTS, GameEngine, localStoragePort } from './engine';
import { HotkeyProvider } from './hotkeys';
import { FullTime } from './screens/FullTime';
import { LeagueHub } from './screens/LeagueHub';
import { MainMenu } from './screens/MainMenu';
import { MatchScreen } from './screens/MatchScreen';
import { PositionSelect } from './screens/PositionSelect';
import { SeasonEnd } from './screens/SeasonEnd';
import { SettingsScreen } from './screens/SettingsScreen';
import { StatsDraft } from './screens/StatsDraft';
import { Training } from './screens/Training';
import { TrophyRoom } from './screens/TrophyRoom';
import type { EngineEvent, PositionKey, Screen, StatKind } from './types';

export default function App() {
  const engine = useMemo(() => new GameEngine({ storage: localStoragePort() }), []);
  useSyncExternalStore(engine.subscribe, engine.getVersion, engine.getVersion);

  const [screen, setScreen] = useState<Screen>('menu');
  const [back, setBack] = useState<'menu' | 'hub'>('menu');
  const [trainMsg, setTrainMsg] = useState('');
  const [confirmReset, setConfirmReset] = useState(false);

  useEffect(() => {
    engine.hydrate();
  }, [engine]);

  const handle = useCallback((event: EngineEvent) => {
    if (event.type === 'full_time') setScreen('full');
    else if (event.type === 'season_end') setScreen('end');
  }, []);

  const goHub = useCallback(() => {
    const event = engine.enterHub();
    if (event.type === 'season_end') setScreen('end');
    else setScreen('hub');
  }, [engine]);

  const goMenu = useCallback(() => {
    setConfirmReset(false);
    setScreen('menu');
  }, []);

  const newRun = useCallback(() => {
    engine.newDraft();
    setScreen('pos');
  }, [engine]);

  const pickPosition = useCallback(
    (position: PositionKey) => {
      engine.setDraftPosition(position);
      setScreen('stats');
    },
    [engine],
  );

  const startRun = useCallback(() => {
    if (engine.finalizeDraft()) goHub();
  }, [engine, goHub]);

  const play = useCallback(() => {
    engine.kickoff();
    setScreen('match');
  }, [engine]);

  const choose = useCallback((index: number) => engine.choose(index), [engine]);

  const advance = useCallback(() => handle(engine.advance()), [engine, handle]);

  const train = useCallback(
    (kind: StatKind, key: string, label: string) => {
      const event = engine.train(kind, key, label);
      if (event.type === 'training') setTrainMsg(event.message);
    },
    [engine],
  );

  const openTrophy = useCallback(
    (from: 'menu' | 'hub') => {
      setBack(from);
      setScreen('trophy');
    },
    [],
  );

  const openSettings = useCallback((from: 'menu' | 'hub') => {
    setBack(from);
    setConfirmReset(false);
    setScreen('settings');
  }, []);

  const leaveOverlay = useCallback(() => {
    setConfirmReset(false);
    if (back === 'hub') goHub();
    else setScreen('menu');
  }, [back, goHub]);

  // Relógio da partida: pausa em oportunidade/resolução e com a aba oculta.
  const running = screen === 'match' && engine.clockRunning;
  const tickMs = engine.tickMs;

  useEffect(() => {
    if (!running) return;
    let timer: number | undefined;

    const stop = () => {
      if (timer !== undefined) {
        window.clearInterval(timer);
        timer = undefined;
      }
    };
    const start = () => {
      stop();
      timer = window.setInterval(() => handle(engine.tick()), tickMs);
    };
    const onVisibility = () => {
      if (document.visibilityState === 'hidden') stop();
      else start();
    };

    if (document.visibilityState !== 'hidden') start();
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      stop();
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [running, tickMs, engine, handle]);

  const career = `${engine.meta.runs} runs · ${engine.meta.seasonsWon} promotions · ${engine.unlockedCount}/${ACHIEVEMENTS.length} achievements · +${engine.bonusPoints} bonus pts`;

  return (
    <HotkeyProvider>
      <div className="rf-crt" />
      <div className="rf-page">
        <div className="rf-shell">
          <Header career={career} />

          {screen === 'menu' ? (
            <MainMenu
              engine={engine}
              onContinue={goHub}
              onNewRun={newRun}
              onTrophy={() => openTrophy('menu')}
              onSettings={() => openSettings('menu')}
            />
          ) : null}

          {screen === 'pos' ? <PositionSelect onPick={pickPosition} onBack={goMenu} /> : null}

          {screen === 'stats' ? (
            <StatsDraft
              engine={engine}
              onStart={startRun}
              onBackToPositions={() => setScreen('pos')}
            />
          ) : null}

          {screen === 'hub' ? (
            <LeagueHub
              engine={engine}
              onPlay={play}
              onTraining={() => {
                setTrainMsg('');
                setScreen('train');
              }}
              onTrophy={() => openTrophy('hub')}
              onSettings={() => openSettings('hub')}
              onMenu={goMenu}
            />
          ) : null}

          {screen === 'train' ? (
            <Training engine={engine} message={trainMsg} onTrain={train} onBack={goHub} />
          ) : null}

          {screen === 'match' ? (
            <MatchScreen engine={engine} onChoose={choose} onAdvance={advance} />
          ) : null}

          {screen === 'full' && engine.fullTime ? (
            <FullTime summary={engine.fullTime} onContinue={goHub} />
          ) : null}

          {screen === 'end' && engine.seasonEnd ? (
            <SeasonEnd summary={engine.seasonEnd} onNewRun={newRun} onMenu={goMenu} />
          ) : null}

          {screen === 'trophy' ? <TrophyRoom engine={engine} onBack={leaveOverlay} /> : null}

          {screen === 'settings' ? (
            <SettingsScreen
              engine={engine}
              confirmReset={confirmReset}
              onAskReset={() => setConfirmReset(true)}
              onConfirmReset={() => {
                engine.resetCareer();
                setConfirmReset(false);
                setScreen('menu');
              }}
              onBack={leaveOverlay}
            />
          ) : null}
        </div>
      </div>
    </HotkeyProvider>
  );
}
