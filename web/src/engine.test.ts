// Espelha os testes do Rust (src/*.rs + tests/*.rs). Se um número aqui divergir
// do Rust, o Rust está certo e o motor do web está errado.
import { describe, expect, it } from 'vitest';

import {
  ACHIEVEMENTS,
  GameEngine,
  MATCHES_PER_SEASON,
  PROMOTION_POINT_TARGET,
  actionMath,
  applyLeadup,
  average,
  bonusCreationPoints,
  costNext,
  countSuccesses,
  isActionUnlocked,
  matchXp,
  memoryStorage,
  messageFor,
  nextStepFor,
  opportunityFits,
  pickScenario,
  refundPrev,
  resolve,
  rollPool,
  tierOf,
  triggerMinutes,
  xpCost,
} from './engine';
import { SCENARIOS } from './scenarios.js';
import type { Opportunity, OpportunityAction, RunState, Skills } from './types';

// ------------------------------------------------------------------ helpers

/** RNG determinístico (LCG) para fluxos onde o valor exato não importa. */
function seeded(seed = 1): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 0x100000000;
  };
}

/** RNG que devolve exatamente as faces pedidas (1..10), na ordem. */
function dice(faces: number[]): () => number {
  let i = 0;
  return () => {
    const face = faces[i++] ?? 1;
    return (face - 1) / 10 + 0.05;
  };
}

const scenario = (id: string): Opportunity => {
  const found = SCENARIOS.find((s) => s.id === id);
  if (!found) throw new Error(`cenário ${id} não existe`);
  return found;
};

const baseSkills = (over: Partial<Skills> = {}): Skills => ({
  shooting: 0,
  dribbling: 0,
  passing: 0,
  tackling: 0,
  positioning: 0,
  ...over,
});

const plainAction = (over: Partial<OpportunityAction> = {}): OpportunityAction => ({
  text: 'test action',
  attribute: 'Vision',
  skill: 'Passing',
  npc_pool_modifier: 0,
  player_dice_modifier: 0,
  player_target_number_modifier: 0,
  outcome_tier_shift: 0,
  situational_modifier_tag: null,
  is_hidden: false,
  min_perception: 0,
  tactical_tag: null,
  success_msg: 'success',
  critical_success_msg: null,
  minor_success_msg: null,
  fail_msg: 'fail',
  critical_fail_msg: null,
  minor_fail_msg: null,
  next_step: null,
  critical_next_step: null,
  ...over,
});

function engineWithRun(run: Partial<RunState> = {}, rng = seeded()): GameEngine {
  const engine = new GameEngine({ rng, storage: memoryStorage() });
  engine.run = {
    position: 'Midfielder',
    attributes: { strength: 2, agility: 2, vision: 2, composure: 2 },
    skills: baseSkills({ passing: 2 }),
    experience: { current_xp: 0, career_total_xp: 0 },
    season: {
      current_match_day: 0,
      team_points: 0,
      team_wins: 0,
      team_draws: 0,
      team_losses: 0,
      player_ratings_history: [],
      results: [],
    },
    ...run,
  } as RunState;
  return engine;
}

// -------------------------------------------------------------------- tiers

describe('tiers por net successes (data_config.rs::from_net_successes)', () => {
  it('classifica os seis tiers', () => {
    expect(tierOf(4)).toBe('CS');
    expect(tierOf(3)).toBe('CS');
    expect(tierOf(2)).toBe('SS');
    expect(tierOf(1)).toBe('MS');
    expect(tierOf(0)).toBe('MF');
    expect(tierOf(-1)).toBe('MF');
    expect(tierOf(-2)).toBe('SF');
    expect(tierOf(-3)).toBe('CF');
    expect(tierOf(-5)).toBe('CF');
  });

  it('aplica o outcome_tier_shift (phase4::test_outcome_tier_shift_dynamic_modifier)', () => {
    expect(tierOf(2 + 0)).toBe('SS');
    expect(tierOf(2 + 1)).toBe('CS');
    expect(tierOf(1 + 1)).toBe('SS');
    expect(tierOf(1 - 1)).toBe('MF');
  });
});

// ---------------------------------------------------------------- resolução

describe('resolve (resolution.rs + outcome_translator.rs)', () => {
  const ctx = {
    attributes: { strength: 1, agility: 1, vision: 3, composure: 1 },
    skills: baseSkills({ passing: 3 }),
    baselineNpcPool: 3,
    momentum: 0,
    rating: 6,
    us: 0,
    them: 0,
    minute: 12,
  };

  it('critical success: +1.5 de rating, gol e momentum +1', () => {
    // 6 dados do jogador (3 vision + 3 passing) e 3 do NPC.
    const rng = dice([10, 10, 10, 10, 1, 1, 9, 1, 1]);
    const r = resolve(plainAction(), ctx, rng);
    expect(r.ps).toBe(4);
    expect(r.ns).toBe(1);
    expect(r.net).toBe(3);
    expect(r.key).toBe('CS');
    expect(r.rating).toBe(7.5);
    expect(r.goal).toBe(1);
    expect(r.us).toBe(1);
    expect(r.tier.mom).toBe(1);
  });

  it('critical blunder: -1.5 de rating, gol do adversário e momentum -1', () => {
    const rng = dice([1, 1, 1, 1, 1, 1, 10, 10, 10]);
    const r = resolve(plainAction(), ctx, rng);
    expect(r.net).toBe(-3);
    expect(r.key).toBe('CF');
    expect(r.rating).toBe(4.5);
    expect(r.goal).toBe(-1);
    expect(r.them).toBe(1);
    expect(r.tier.mom).toBe(-1);
  });

  it('minor success mantém o placar (gol só a partir de eff ≥ 2)', () => {
    const rng = dice([10, 1, 1, 1, 1, 1, 1, 1, 1]);
    const r = resolve(plainAction(), ctx, rng);
    expect(r.net).toBe(1);
    expect(r.key).toBe('MS');
    expect(r.rating).toBe(6.5);
    expect(r.goal).toBe(0);
  });

  it('rating fica preso entre 1 e 10', () => {
    const low = resolve(plainAction(), { ...ctx, rating: 1.5 }, dice([1, 1, 1, 1, 1, 1, 10, 10, 10]));
    expect(low.rating).toBe(1);
    const high = resolve(
      plainAction(),
      { ...ctx, rating: 9.5 },
      dice([10, 10, 10, 10, 1, 1, 9, 1, 1]),
    );
    expect(high.rating).toBe(10);
  });

  it('tier shift converte net +1 em solid success com gol', () => {
    const rng = dice([10, 1, 1, 1, 1, 1, 1, 1, 1]);
    const r = resolve(plainAction({ outcome_tier_shift: 1 }), ctx, rng);
    expect(r.net).toBe(1);
    expect(r.eff).toBe(2);
    expect(r.key).toBe('SS');
    expect(r.goal).toBe(1);
  });

  it('escolhe a mensagem e o passo encadeado por tier', () => {
    const chained = { ...scenario('mid_one_two_sequence'), id: 'chain' } as Opportunity;
    const action = plainAction({
      critical_success_msg: 'crit',
      minor_success_msg: 'minor',
      critical_fail_msg: 'blunder',
      minor_fail_msg: 'slip',
      next_step: chained,
      critical_next_step: null,
    });
    expect(messageFor(action, 'CS')).toBe('crit');
    expect(messageFor(action, 'SS')).toBe('success');
    expect(messageFor(action, 'MS')).toBe('minor');
    expect(messageFor(action, 'MF')).toBe('slip');
    expect(messageFor(action, 'SF')).toBe('fail');
    expect(messageFor(action, 'CF')).toBe('blunder');
    expect(nextStepFor(action, 'CS')).toBe(chained);
    expect(nextStepFor(action, 'SS')).toBe(chained);
    expect(nextStepFor(action, 'MF')).toBeNull();
  });
});

// --------------------------------------------------------------- dice pools

describe('pools e target number (OpportunityAction)', () => {
  it('pool = attr + skill + modificador + momentum, mínimo 1', () => {
    const ctx = {
      attributes: { strength: 3, agility: 1, vision: 1, composure: 1 },
      skills: baseSkills({ tackling: 2 }),
      baselineNpcPool: 3,
      momentum: 1,
    };
    const m = actionMath(plainAction({ attribute: 'Strength', skill: 'Tackling' }), ctx);
    expect(m.av).toBe(3);
    expect(m.sv).toBe(2);
    expect(m.pool).toBe(6);
    expect(m.npc).toBe(3);

    const drained = actionMath(
      plainAction({ attribute: 'Strength', skill: 'Tackling', player_dice_modifier: -9 }),
      ctx,
    );
    expect(drained.pool).toBe(1);
  });

  it('pool do NPC = baseline + modificador, mínimo 1', () => {
    const ctx = {
      attributes: { strength: 1, agility: 1, vision: 1, composure: 1 },
      skills: baseSkills(),
      baselineNpcPool: 2,
      momentum: 0,
    };
    expect(actionMath(plainAction({ npc_pool_modifier: 1 }), ctx).npc).toBe(3);
    expect(actionMath(plainAction({ npc_pool_modifier: -5 }), ctx).npc).toBe(1);
  });

  it('skill 0 sobe a dificuldade em 1 (game_adjustments::adjustment7)', () => {
    const ctx = {
      attributes: { strength: 1, agility: 1, vision: 1, composure: 1 },
      skills: baseSkills({ passing: 0 }),
      baselineNpcPool: 2,
      momentum: 0,
    };
    const untrained = actionMath(plainAction({ skill: 'Passing' }), ctx);
    const trained = actionMath(plainAction({ skill: 'Passing' }), {
      ...ctx,
      skills: baseSkills({ passing: 1 }),
    });
    expect(untrained.tn).toBe(9);
    expect(trained.tn).toBe(8);
    expect(untrained.tn).toBe(trained.tn + 1);
  });

  it('target number fica preso entre 2 e 10', () => {
    const ctx = {
      attributes: { strength: 1, agility: 1, vision: 1, composure: 1 },
      skills: baseSkills({ passing: 2 }),
      baselineNpcPool: 2,
      momentum: 0,
    };
    expect(actionMath(plainAction({ player_target_number_modifier: -9 }), ctx).tn).toBe(2);
    expect(actionMath(plainAction({ player_target_number_modifier: 9 }), ctx).tn).toBe(10);
  });

  it('rollPool devolve n dados de 1 a 10 e conta sucessos por TN', () => {
    const rolls = rollPool(200, seeded(7));
    expect(rolls).toHaveLength(200);
    expect(Math.min(...rolls)).toBeGreaterThanOrEqual(1);
    expect(Math.max(...rolls)).toBeLessThanOrEqual(10);
    expect(countSuccesses([10, 9, 8, 7, 2], 8)).toBe(3);
    expect(countSuccesses([10, 9, 8, 7, 2], 7)).toBe(4);
  });
});

// ------------------------------------------------------------------- custos

describe('custos de criação e de treino (data_config.rs)', () => {
  it('o N-ésimo ponto custa N e o refund devolve o mesmo', () => {
    expect(costNext(1, 1)).toBe(1);
    expect(costNext(2, 1)).toBe(2);
    expect(costNext(3, 1)).toBe(3);
    expect(costNext(4, 1)).toBe(4);
    expect(costNext(5, 1)).toBe(Infinity);

    expect(refundPrev(5, 1)).toBe(4);
    expect(refundPrev(4, 1)).toBe(3);
    expect(refundPrev(2, 1)).toBe(1);
    expect(refundPrev(1, 1)).toBe(0);

    // skills começam em 0
    expect(costNext(0, 0)).toBe(1);
    expect(costNext(3, 0)).toBe(4);
  });

  it('XP de treino: atributo 200 × nível, skill 100 × nível', () => {
    expect(xpCost('attributes', 1)).toBe(400);
    expect(xpCost('attributes', 3)).toBe(800);
    expect(xpCost('skills', 0)).toBe(100);
    expect(xpCost('skills', 2)).toBe(300);
  });

  it('XP da partida = 50 + round(rating × 10) (progression.rs)', () => {
    expect(matchXp(6.5)).toBe(115);
    expect(matchXp(9.5)).toBe(145);
    expect(matchXp(6.0)).toBe(110);
    expect(matchXp(12)).toBe(150);
    expect(matchXp(0)).toBe(60);
  });
});

// ------------------------------------------------------- dados dos cenários

describe('catálogo de cenários (gerado de match_director.rs)', () => {
  it('tem os 12 cenários do Rust', () => {
    expect(SCENARIOS).toHaveLength(12);
  });

  it('filtra por posição (phase4::test_position_based_scenario_filtering)', () => {
    const forPosition = (position: Parameters<typeof opportunityFits>[1]) =>
      SCENARIOS.filter((s) => opportunityFits(s, position, baseSkills({ shooting: 5 }))).map(
        (s) => s.id,
      );

    expect(forPosition('Defender')).toEqual(
      expect.arrayContaining(['def_counter_stop', 'def_aerial_clearance', 'shared_penalty_kick']),
    );
    expect(forPosition('Defender')).not.toContain('st_box_poach');
    expect(forPosition('Striker')).toEqual(
      expect.arrayContaining(['st_box_poach', 'st_breakaway_1v1', 'shared_penalty_kick']),
    );
    expect(forPosition('Striker')).not.toContain('def_counter_stop');
    expect(forPosition('Midfielder')).toEqual(
      expect.arrayContaining(['mid_transition_orchestrate', 'mid_one_two_sequence']),
    );
    expect(forPosition('Winger')).toContain('wgr_flank_takeon');
    expect(forPosition('Goalkeeper')).toEqual(
      expect.arrayContaining([
        'gk_one_on_one_breakaway',
        'gk_long_range_screamer',
        'gk_dangerous_cross_claim',
      ]),
    );
  });

  it('pênalti exige shooting ≥ 3 (game_adjustments::adjustment2)', () => {
    const penalty = scenario('shared_penalty_kick');
    expect(penalty.min_shooting).toBe(3);
    expect(opportunityFits(penalty, 'Striker', baseSkills({ shooting: 2 }))).toBe(false);
    expect(opportunityFits(penalty, 'Defender', baseSkills({ shooting: 3 }))).toBe(true);
  });

  it('pools da Divisão 4 ficam entre 2 e 3 dados (game_adjustments::adjustment3)', () => {
    const check = (opp: Opportunity) => {
      expect(opp.baseline_npc_pool).toBeGreaterThanOrEqual(2);
      expect(opp.baseline_npc_pool).toBeLessThanOrEqual(3);
      for (const action of opp.actions) {
        if (action.next_step) check(action.next_step);
        if (action.critical_next_step) check(action.critical_next_step);
      }
    };
    SCENARIOS.forEach(check);
  });

  it('cada cenário tem ≥ 3 ações explícitas e ≥ 1 oculta', () => {
    for (const opp of SCENARIOS) {
      expect(opp.actions.filter((a) => !a.is_hidden).length).toBeGreaterThanOrEqual(3);
      expect(opp.actions.filter((a) => a.is_hidden).length).toBeGreaterThanOrEqual(1);
      expect(opp.actions.length).toBeGreaterThanOrEqual(4);
    }
  });

  it('percepção destrava as ações ocultas (phase4::test_hidden_tactical_action_perception_checks)', () => {
    const bicycle = scenario('st_box_poach').actions.find(
      (a) => a.is_hidden && a.text.includes('Bicycle Kick'),
    )!;
    expect(bicycle.min_perception).toBe(5);
    expect(isActionUnlocked(bicycle, 4)).toBe(false);
    expect(isActionUnlocked(bicycle, 5)).toBe(true);

    const offside = scenario('def_counter_stop').actions.find(
      (a) => a.is_hidden && a.text.includes('Offside Trap'),
    )!;
    expect(offside.min_perception).toBe(4);
    expect(isActionUnlocked(offside, 3)).toBe(false);
    expect(isActionUnlocked(offside, 4)).toBe(true);
  });

  it('mantém as sequências encadeadas (phase4::test_multi_step_event_complexity_chain)', () => {
    const tackle = scenario('def_counter_stop').actions.find((a) =>
      a.text.includes('Slide Tackle'),
    )!;
    expect(tackle.critical_next_step).not.toBeNull();
    expect(tackle.critical_next_step!.id).toBe('def_counter_breakout');
    expect(tackle.critical_next_step!.is_chain_step).toBe(true);
    expect(tackle.critical_next_step!.chain_step_index).toBe(2);
    expect(tackle.critical_next_step!.actions.length).toBeGreaterThanOrEqual(4);

    const oneTwo = scenario('mid_one_two_sequence').actions.find((a) =>
      a.text.includes('One-Two Pass'),
    )!;
    expect(oneTwo.critical_next_step!.id).toBe('mid_one_two_return');
    expect(oneTwo.critical_next_step!.chain_step_index).toBe(2);
  });
});

// ------------------------------------------------------------------ lead-up

describe('applyLeadup (match_director.rs::simulate_precursor_leadup)', () => {
  it('soma os deltas na ação indicada e não mexe no cenário original', () => {
    const source = scenario('def_counter_stop');
    const before = JSON.stringify(source);
    const applied = applyLeadup(source, () => 0); // primeiro lead-up: heavy_touch

    expect(JSON.stringify(source)).toBe(before);
    expect(applied.simulated_leadup?.id).toBe('heavy_touch');

    const adjustment = applied.simulated_leadup!.action_adjustments[0];
    const action = applied.actions[adjustment.action_index];
    const original = source.actions[adjustment.action_index];
    expect(action.player_dice_modifier).toBe(
      original.player_dice_modifier + adjustment.player_dice_delta,
    );
    expect(action.player_target_number_modifier).toBe(
      original.player_target_number_modifier + adjustment.target_number_delta,
    );
    expect(action.outcome_tier_shift).toBe(
      original.outcome_tier_shift + adjustment.tier_shift_delta,
    );
    expect(action.situational_modifier_tag).toBe(adjustment.reason_tag);
  });

  it('pickScenario só sorteia cenários elegíveis', () => {
    const rng = seeded(3);
    for (let i = 0; i < 60; i++) {
      const opp = pickScenario(SCENARIOS, 'Goalkeeper', baseSkills(), rng);
      expect(opportunityFits(opp, 'Goalkeeper', baseSkills())).toBe(true);
      expect(opp.is_chain_step).toBe(false);
    }
  });
});

// ------------------------------------------------------------------ relógio

describe('relógio da partida (match_director.rs::match_clock_system)', () => {
  it('sorteia 5 minutos-gatilho distintos entre 1 e 89', () => {
    const minutes = triggerMinutes(5, 90, seeded(11));
    expect(minutes).toHaveLength(5);
    expect(new Set(minutes).size).toBe(5);
    expect([...minutes].sort((a, b) => a - b)).toEqual(minutes);
    expect(Math.min(...minutes)).toBeGreaterThanOrEqual(1);
    expect(Math.max(...minutes)).toBeLessThanOrEqual(89);
  });
});

// ------------------------------------------------------------- criação/draft

describe('criação de personagem (character_creation.rs)', () => {
  it('pool base é 12 + bônus de achievements', () => {
    const engine = new GameEngine({ storage: memoryStorage() });
    engine.newDraft();
    expect(engine.draft!.pool).toBe(12);

    engine.meta = { ...engine.meta, unlocked: ['div3_promotion', 'first_win'] };
    engine.newDraft();
    expect(engine.draft!.pool).toBe(16); // 12 + 3 + 1
    expect(bonusCreationPoints(['div3_promotion', 'first_win'])).toBe(4);
  });

  it('desconta o custo crescente e devolve no decremento', () => {
    const engine = new GameEngine({ storage: memoryStorage() });
    engine.newDraft();
    engine.setDraftPosition('Striker');

    engine.bump('attributes', 'strength', 1); // 1→2 custa 1
    expect(engine.draft!.left).toBe(11);
    engine.bump('attributes', 'strength', 1); // 2→3 custa 2
    expect(engine.draft!.left).toBe(9);
    engine.bump('attributes', 'strength', 1); // 3→4 custa 3
    expect(engine.draft!.attributes.strength).toBe(4);
    expect(engine.draft!.left).toBe(6);

    engine.bump('attributes', 'strength', -1); // refund 3
    expect(engine.draft!.attributes.strength).toBe(3);
    expect(engine.draft!.left).toBe(9);

    engine.bump('skills', 'shooting', 1); // 0→1 custa 1
    expect(engine.draft!.skills.shooting).toBe(1);
    expect(engine.draft!.left).toBe(8);
  });

  it('não deixa gastar mais que o pool nem passar do cap 5', () => {
    const engine = new GameEngine({ storage: memoryStorage() });
    engine.newDraft();
    engine.setDraftPosition('Striker');
    // 1+2+3+4 = 10 pontos para levar strength a 5
    for (let i = 0; i < 6; i++) engine.bump('attributes', 'strength', 1);
    expect(engine.draft!.attributes.strength).toBe(5);
    expect(engine.draft!.left).toBe(2);

    // sobram 2: agility 1→2 (1) e 2→3 (2) não cabem juntos
    engine.bump('attributes', 'agility', 1);
    expect(engine.draft!.left).toBe(1);
    engine.bump('attributes', 'agility', 1);
    expect(engine.draft!.attributes.agility).toBe(2);
    expect(engine.draft!.left).toBe(1);
  });

  it('finaliza a run e conta a tentativa no meta profile', () => {
    const engine = new GameEngine({ storage: memoryStorage() });
    engine.newDraft();
    expect(engine.finalizeDraft()).toBe(false); // sem posição
    engine.setDraftPosition('Winger');
    expect(engine.finalizeDraft()).toBe(true);
    expect(engine.run!.position).toBe('Winger');
    expect(engine.run!.season.current_match_day).toBe(0);
    expect(engine.meta.runs).toBe(1);
  });
});

// ------------------------------------------------------------------- treino

describe('training ground (progression.rs)', () => {
  it('cobra o XP certo e recusa sem saldo', () => {
    const engine = engineWithRun();
    engine.run!.experience = { current_xp: 350, career_total_xp: 350 };

    const denied = engine.train('attributes', 'strength', 'Strength');
    expect(denied).toEqual({
      type: 'training',
      ok: false,
      message: 'Not enough XP — Strength +1 costs 600 XP.', // strength 2 → 200 × 3
    });

    const ok = engine.train('skills', 'passing', 'Passing');
    expect(ok.type).toBe('training');
    expect(ok).toMatchObject({ ok: true, message: '✅ Passing raised to 3 for 300 XP.' });
    expect(engine.run!.skills.passing).toBe(3);
    expect(engine.run!.experience.current_xp).toBe(50);
  });

  it('recusa acima do cap', () => {
    const engine = engineWithRun();
    engine.run!.experience = { current_xp: 9999, career_total_xp: 9999 };
    engine.run!.skills = baseSkills({ shooting: 5 });
    expect(engine.train('skills', 'shooting', 'Shooting')).toMatchObject({
      ok: false,
      message: 'Shooting is already at the maximum cap (5).',
    });
  });
});

// ---------------------------------------------------------------- temporada

describe('temporada e achievements (season.rs + achievements.rs)', () => {
  /** Joga uma partida inteira forçando o placar e o rating finais. */
  function playMatch(engine: GameEngine, us: number, them: number, rating: number) {
    engine.kickoff();
    const match = engine.match!;
    match.us = us;
    match.them = them;
    match.rating = rating;
    match.minute = 90;
    match.triggers = [];
    match.opp = null;
    return engine.tick();
  }

  it('3/1/0 pontos, histórico de rating e XP por partida', () => {
    const engine = engineWithRun();

    let event = playMatch(engine, 2, 1, 7.5);
    expect(event.type).toBe('full_time');
    expect(engine.run!.season.team_points).toBe(3);
    expect(engine.run!.season.team_wins).toBe(1);
    expect(engine.run!.experience.current_xp).toBe(125); // 50 + 75

    event = playMatch(engine, 1, 1, 6.5);
    expect(engine.run!.season.team_points).toBe(4);
    expect(engine.run!.season.team_draws).toBe(1);
    expect(engine.run!.experience.current_xp).toBe(240); // + 115

    event = playMatch(engine, 0, 2, 4.0);
    expect(engine.run!.season.team_points).toBe(4);
    expect(engine.run!.season.team_losses).toBe(1);
    expect(engine.run!.season.player_ratings_history).toEqual([7.5, 6.5, 4.0]);
    expect(average(engine.run!.season.player_ratings_history)).toBe(6);
    expect(engine.run!.season.current_match_day).toBe(3);
  });

  it('promove com ≥ 10 pontos ao fim das 5 rodadas', () => {
    const engine = engineWithRun();
    for (let i = 0; i < 4; i++) {
      playMatch(engine, 1, 0, 7);
      expect(engine.enterHub().type).toBe('noop');
    }
    playMatch(engine, 1, 0, 7);
    const event = engine.enterHub();
    expect(event.type).toBe('season_end');
    expect(engine.seasonEnd!.kind).toBe('promoted');
    expect(engine.run).toBeNull(); // roguelike: a run morre no fim da temporada
    expect(engine.meta.seasonsWon).toBe(1);
    expect(engine.meta.unlocked).toContain('div3_promotion');
    expect(engine.seasonEnd!.stats[0].value).toBe(`15 / ${PROMOTION_POINT_TARGET}`);
    expect(engine.seasonEnd!.stats[3].value).toBe(`${MATCHES_PER_SEASON} / ${MATCHES_PER_SEASON}`);
  });

  it('demite com média abaixo de 5.0 no meio da campanha', () => {
    const engine = engineWithRun();
    playMatch(engine, 0, 3, 3.0);
    const event = engine.enterHub();
    expect(event.type).toBe('season_end');
    expect(engine.seasonEnd!.kind).toBe('fired');
    expect(engine.run).toBeNull();
  });

  it('média exatamente 5.0 mantém o emprego', () => {
    const engine = engineWithRun();
    playMatch(engine, 1, 1, 5.0);
    expect(engine.enterHub().type).toBe('noop');
    expect(engine.run).not.toBeNull();
  });

  it('termina sem promoção com menos de 10 pontos', () => {
    const engine = engineWithRun();
    for (let i = 0; i < 5; i++) playMatch(engine, 1, 1, 6);
    expect(engine.enterHub().type).toBe('season_end');
    expect(engine.seasonEnd!.kind).toBe('missed');
  });

  it('desbloqueia first_win, clean_sheet e masterclass', () => {
    const engine = engineWithRun();
    playMatch(engine, 2, 1, 7); // vitória sofrendo gol
    expect(engine.meta.unlocked).toContain('first_win');
    expect(engine.meta.unlocked).not.toContain('clean_sheet');

    playMatch(engine, 1, 0, 9.0); // vitória sem sofrer gol e rating 9
    expect(engine.meta.unlocked).toContain('clean_sheet');
    expect(engine.meta.unlocked).toContain('masterclass');
    expect(engine.meta.matchesPlayed).toBe(2);
    expect(bonusCreationPoints(engine.meta.unlocked)).toBe(5); // 1 + 2 + 2
  });

  it('clean_sheet é o único achievement secreto', () => {
    const secret = ACHIEVEMENTS.filter((a) => a.secret);
    expect(secret).toHaveLength(1);
    expect(secret[0].id).toBe('clean_sheet');
  });
});

// ------------------------------------------------------------ fluxo completo

describe('fluxo da partida pelo GameEngine', () => {
  it('para o relógio na oportunidade, resolve e volta a correr', () => {
    const engine = engineWithRun({ position: 'Midfielder' }, seeded(42));
    engine.kickoff();
    engine.match!.triggers = [3];

    expect(engine.tick().type).toBe('minute');
    expect(engine.tick().type).toBe('minute');
    const event = engine.tick();
    expect(event.type).toBe('opportunity');
    expect(engine.clockRunning).toBe(false);
    expect(engine.tick().type).toBe('noop'); // relógio parado com decisão na tela

    const resolution = engine.choose(0);
    expect(resolution.type).toBe('resolution');
    expect(engine.match!.opp).toBeNull();
    expect(engine.result).not.toBeNull();

    const after = engine.advance();
    expect(['minute', 'chain', 'full_time']).toContain(after.type);
    expect(engine.result).toBeNull();
  });

  it('escreve resolução e gol no feed', () => {
    const engine = engineWithRun();
    engine.kickoff();
    engine.match!.opp = applyLeadup(
      pickScenario(SCENARIOS, 'Midfielder', engine.run!.skills, seeded(2)),
      seeded(2),
    );
    engine.match!.minute = 20;
    engine.result = resolve(
      plainAction(),
      {
        attributes: engine.run!.attributes,
        skills: engine.run!.skills,
        baselineNpcPool: 2,
        momentum: 0,
        rating: 6,
        us: 0,
        them: 0,
        minute: 20,
      },
      dice([10, 10, 10, 10, 1, 1]),
    );
    engine.match!.opp = null;
    engine.advance();

    const feed = engine.match!.feed;
    expect(feed.some((l) => l.text.includes('CRITICAL SUCCESS'))).toBe(true);
    expect(feed.some((l) => l.kind === 'goal')).toBe(true);
  });

  it('encadeia o passo 2 quando a ação tem next_step', () => {
    const engine = engineWithRun({ position: 'Defender' });
    engine.kickoff();
    engine.match!.minute = 30;
    const chained = scenario('def_counter_stop').actions.find((a) =>
      a.text.includes('Slide Tackle'),
    )!.critical_next_step!;
    engine.result = {
      ...resolve(
        plainAction({ critical_next_step: chained }),
        {
          attributes: engine.run!.attributes,
          skills: engine.run!.skills,
          baselineNpcPool: 2,
          momentum: 0,
          rating: 6,
          us: 0,
          them: 0,
          minute: 30,
        },
        dice([10, 10, 10, 10, 1, 1]),
      ),
    };
    const event = engine.advance();
    expect(event.type).toBe('chain');
    expect(engine.match!.opp!.id).toBe('def_counter_breakout');
    expect(engine.match!.opp!.is_chain_step).toBe(true);
    expect(engine.match!.chain).toBe(1);
  });

  it('mantém no máximo 70 linhas no feed', () => {
    const engine = engineWithRun();
    engine.kickoff();
    engine.match!.triggers = [];
    for (let i = 0; i < 89; i++) engine.tick();
    expect(engine.match!.feed.length).toBeLessThanOrEqual(70);
  });
});

// -------------------------------------------------------------- persistência

describe('persistência em localStorage (mesmo shape do SaveData)', () => {
  it('salva, recarrega e apaga a run', () => {
    const storage = memoryStorage();
    const engine = new GameEngine({ storage });
    engine.newDraft();
    engine.setDraftPosition('Striker');
    engine.bump('skills', 'shooting', 1);
    engine.finalizeDraft();

    const reloaded = new GameEngine({ storage });
    reloaded.hydrate();
    expect(reloaded.run).toEqual(engine.run);
    expect(reloaded.meta.runs).toBe(1);
    expect(Object.keys(reloaded.run!)).toEqual([
      'position',
      'attributes',
      'skills',
      'experience',
      'season',
    ]);

    reloaded.resetCareer();
    const wiped = new GameEngine({ storage });
    wiped.hydrate();
    expect(wiped.run).toBeNull();
    expect(wiped.meta.runs).toBe(0);
  });

  it('guarda as configurações', () => {
    const storage = memoryStorage();
    const engine = new GameEngine({ storage });
    engine.cycleSpeed();
    engine.cycleDice();
    expect(engine.settings).toEqual({ speed: 'Fast', dice: 'full' });

    const reloaded = new GameEngine({ storage });
    reloaded.hydrate();
    expect(reloaded.settings).toEqual({ speed: 'Fast', dice: 'full' });
    expect(reloaded.tickMs).toBe(150);
  });
});
