import { useEffect, useRef } from 'react';

import {
  GameEngine,
  MOMENTUM_LINE,
  WOD_TARGET_NUMBER,
  actionMath,
  isActionUnlocked,
  padMinute,
  perceptionOf,
  round1,
} from '../engine';
import { useHotkeys } from '../hotkeys';
import type { FeedKind, TierTone } from '../types';

interface Props {
  engine: GameEngine;
  onChoose: (index: number) => void;
  onAdvance: () => void;
}

const TONE_COLOR: Record<TierTone, string> = {
  good: 'var(--green)',
  warn: 'var(--amber)',
  bad: 'var(--danger)',
};

const FEED_CLASS: Record<FeedKind, string> = {
  clock: 'rf-feed-clock',
  event: 'rf-feed-text rf-feed-event',
  good: 'rf-feed-text rf-feed-good',
  bad: 'rf-feed-text rf-feed-bad',
  goal: 'rf-feed-text rf-feed-goal',
};

export function MatchScreen({ engine, onChoose, onAdvance }: Props) {
  const feedRef = useRef<HTMLDivElement>(null);
  const match = engine.match;
  const run = engine.run;
  const result = engine.result;
  const dice = engine.settings.dice;

  // Auto-scroll do feed — scrollTop, nunca scrollIntoView (não move a página).
  useEffect(() => {
    const el = feedRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  });

  const opportunity = match?.opp ?? null;
  const perception = run ? perceptionOf(run.attributes, run.skills) : 0;

  const visibleActions =
    opportunity && run
      ? opportunity.actions
          .map((action, index) => ({ action, index }))
          .filter(({ action }) => isActionUnlocked(action, perception))
      : [];

  const lockedActions =
    opportunity && run
      ? opportunity.actions.filter((action) => !isActionUnlocked(action, perception))
      : [];

  useHotkeys(
    visibleActions.map(({ index }) => () => onChoose(index)),
    result ? onAdvance : undefined,
  );

  if (!match || !run) return null;

  const momentumLabel =
    match.momentum > 0 ? '+1 die' : match.momentum < 0 ? '−1 die' : 'level';
  const momentumColor =
    match.momentum > 0 ? 'var(--green)' : match.momentum < 0 ? 'oklch(0.66 0.18 25)' : 'var(--text-dim)';

  const leadup = opportunity?.simulated_leadup ?? null;
  const leadTitle = leadup
    ? leadup.title
    : opportunity?.context_preamble
      ? 'SEQUENCE'
      : 'MOMENTUM';
  const leadText = leadup
    ? leadup.narrative
    : (opportunity?.context_preamble ?? (match.lastTier ? MOMENTUM_LINE[match.lastTier] : ''));

  const accent = result ? TONE_COLOR[result.tier.tone] : TONE_COLOR.good;

  return (
    <div style={{ display: 'flex', flexWrap: 'wrap', gap: 18, alignItems: 'flex-start' }}>
      <div className="rf-col" style={{ flex: '1 1 440px', minWidth: 290, gap: 14 }}>
        <div className="rf-scoreboard">
          <span className="rf-clock">{padMinute(match.minute)}</span>
          <span className="rf-score">
            {match.us} – {match.them}
          </span>
          <div className="rf-col" style={{ gap: 1 }}>
            <span className="rf-mini-label">RATING</span>
            <span className="rf-mini-value">{round1(match.rating).toFixed(1)}</span>
          </div>
          <div className="rf-col" style={{ gap: 1 }}>
            <span className="rf-mini-label">MOMENTUM</span>
            <span className="rf-mini-value" style={{ color: momentumColor }}>
              {momentumLabel}
            </span>
          </div>
          <span style={{ flex: 1 }} />
          <button className="rf-speed-btn" onClick={() => engine.cycleSpeed()} type="button">
            SPEED · {engine.settings.speed}
          </button>
        </div>

        {opportunity && !result ? (
          <div className="rf-opp-card rf-in">
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 10,
                flexWrap: 'wrap',
                marginBottom: 11,
              }}
            >
              <span className="rf-opp-badge">
                {opportunity.is_chain_step
                  ? `CHAINED SEQUENCE · STEP ${opportunity.chain_step_index}`
                  : `MINUTE ${match.minute} · OPPORTUNITY`}
              </span>
              <span style={{ fontSize: 15, fontWeight: 700 }}>{opportunity.title}</span>
            </div>

            {leadText ? (
              <>
                <div className="rf-lead-title" style={{ marginBottom: 5 }}>
                  ⚡ MATCH LEAD-UP · {leadTitle}
                </div>
                <div className="rf-lead-text" style={{ marginBottom: 10 }}>
                  {leadText}
                </div>
              </>
            ) : null}

            <div className="rf-opp-desc" style={{ marginBottom: 16 }}>
              {opportunity.description}
            </div>

            <div style={{ fontSize: 10, letterSpacing: '0.14em', color: 'oklch(0.58 0.012 145)', marginBottom: 8 }}>
              CHOOSE YOUR ACTION
            </div>

            <div className="rf-col" style={{ gap: 8 }}>
              {visibleActions.map(({ action, index }, position) => {
                const math = actionMath(action, {
                  attributes: run.attributes,
                  skills: run.skills,
                  baselineNpcPool: opportunity.baseline_npc_pool,
                  momentum: match.momentum,
                });
                let meta = `${action.attribute} ${math.av} + ${action.skill} ${math.sv}`;
                if (dice !== 'off') {
                  meta += ` · ${math.pool}d vs ${math.npc}d · TN ${math.tn}+`;
                }
                if (dice === 'full') {
                  if (action.outcome_tier_shift) {
                    meta += ` · tier shift ${action.outcome_tier_shift > 0 ? '+' : ''}${action.outcome_tier_shift}`;
                  }
                  if (match.momentum) {
                    meta += ` · momentum ${match.momentum > 0 ? '+1' : '−1'}`;
                  }
                  if (math.sv === 0) meta += ' · untrained +1 diff';
                  if (action.situational_modifier_tag) {
                    meta += ` · ${action.situational_modifier_tag}`;
                  }
                }
                return (
                  <button
                    className="rf-btn"
                    key={`${action.text}-${index}`}
                    onClick={() => onChoose(index)}
                    type="button"
                  >
                    <span className="rf-key">{position + 1}</span>
                    <span className="rf-col" style={{ gap: 3 }}>
                      <span
                        style={{
                          fontSize: 13.5,
                          fontWeight: 600,
                          color: action.tactical_tag ? 'var(--amber)' : 'var(--text)',
                        }}
                      >
                        {action.tactical_tag ? `${action.tactical_tag} ` : ''}
                        {action.text}
                      </span>
                      <span className="rf-action-meta">{meta}</span>
                    </span>
                  </button>
                );
              })}

              {lockedActions.map((action, i) => (
                <div className="rf-locked" key={`locked-${i}`}>
                  🔒 Hidden tactical action — requires Vision + Positioning ≥ {action.min_perception}{' '}
                  (you have {perception})
                </div>
              ))}
            </div>
          </div>
        ) : null}

        {result ? (
          <div
            className="rf-in"
            style={{
              border: `1px solid ${accent}`,
              background: 'oklch(0.195 0.012 150)',
              padding: 16,
            }}
          >
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 10,
                flexWrap: 'wrap',
                marginBottom: 11,
              }}
            >
              <span
                style={{
                  fontSize: 10,
                  letterSpacing: '0.12em',
                  fontWeight: 700,
                  padding: '3px 7px',
                  background: accent,
                  color: 'oklch(0.18 0.02 150)',
                }}
              >
                {result.tier.label}
              </span>
              <span style={{ fontSize: 11.5, color: 'var(--text-dim)' }}>
                minute {result.minute}
              </span>
            </div>

            <div
              style={{
                fontSize: 14,
                lineHeight: 1.6,
                fontWeight: 600,
                textWrap: 'pretty',
                color: accent,
              }}
            >
              {result.msg}
            </div>

            {dice !== 'off' ? (
              <div className="rf-col rf-res-divider" style={{ gap: 7 }}>
                <DiceRow
                  label="YOU"
                  rolls={result.pr}
                  targetNumber={result.tn}
                  mine
                  line={`${result.ps} success${result.ps === 1 ? '' : 'es'} · ${result.pool}d at TN ${result.tn}+`}
                />
                <DiceRow
                  label="OPPONENT"
                  rolls={result.nr}
                  targetNumber={WOD_TARGET_NUMBER}
                  mine={false}
                  line={`${result.ns} success${result.ns === 1 ? '' : 'es'} · ${result.npc}d at TN ${WOD_TARGET_NUMBER}+`}
                />
                <div style={{ fontSize: 11.5, color: 'oklch(0.70 0.012 145)' }}>
                  Net {result.net > 0 ? `+${result.net}` : result.net}
                  {result.action.outcome_tier_shift
                    ? ` · tier shift ${result.action.outcome_tier_shift > 0 ? '+' : ''}${result.action.outcome_tier_shift} → effective ${result.eff > 0 ? `+${result.eff}` : result.eff}`
                    : ''}{' '}
                  → {result.tier.label}
                </div>
              </div>
            ) : null}

            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 14,
                flexWrap: 'wrap',
                marginTop: 14,
                paddingTop: 12,
                borderTop: '1px solid oklch(0.30 0.014 150)',
              }}
            >
              <span style={{ fontSize: 12, color: 'oklch(0.74 0.012 145)' }}>
                Rating {round1(result.oldRating).toFixed(1)} → {round1(result.rating).toFixed(1)} (
                {result.tier.impact > 0 ? '+' : ''}
                {result.tier.impact.toFixed(1)})
              </span>
              <span style={{ fontSize: 12, color: 'oklch(0.74 0.012 145)' }}>
                Score {result.us} – {result.them}
              </span>
              <span style={{ flex: '1 1 10px' }} />
              <button className="rf-primary rf-sm" onClick={onAdvance} type="button">
                {result.next ? 'NEXT PHASE →' : 'RESUME MATCH →'}
              </button>
            </div>
          </div>
        ) : null}

        {!opportunity && !result && match.active ? (
          <div className="rf-waiting">
            The match is flowing. Next decision incoming
            <span style={{ animation: 'rfBlink 1s steps(1) infinite' }}>…</span>
          </div>
        ) : null}
      </div>

      <div className="rf-feed-shell">
        <div className="rf-feed-header">LIVE FEED</div>
        <div className="rf-feed" ref={feedRef}>
          {match.feed.map((line) => (
            <div className="rf-feed-row" key={line.k}>
              <span className="rf-feed-min">{line.min}</span>
              <span className={FEED_CLASS[line.kind]}>{line.text}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

function DiceRow({
  label,
  rolls,
  targetNumber,
  mine,
  line,
}: {
  label: string;
  rolls: number[];
  targetNumber: number;
  mine: boolean;
  line: string;
}) {
  return (
    <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
      <span
        style={{
          fontSize: 10,
          letterSpacing: '0.1em',
          color: 'oklch(0.58 0.012 145)',
          width: 56,
          flex: 'none',
        }}
      >
        {label}
      </span>
      {rolls.map((value, i) => {
        const hit = value >= targetNumber;
        const style = hit
          ? mine
            ? {
                borderColor: 'oklch(0.60 0.13 148)',
                color: 'oklch(0.82 0.15 148)',
                background: 'oklch(0.24 0.04 148)',
              }
            : {
                borderColor: 'oklch(0.55 0.15 25)',
                color: 'oklch(0.74 0.17 25)',
                background: 'oklch(0.24 0.05 25)',
              }
          : undefined;
        return (
          <span className="rf-die" key={i} style={style}>
            {value}
          </span>
        );
      })}
      <span className="rf-res-line">{line}</span>
    </div>
  );
}
