// Motor do rogueFoot web — regras portadas de src/*.rs.
// Sem React, sem DOM: só funções puras + a classe GameEngine, que guarda o
// estado e devolve eventos. Qualquer divergência com o Rust é bug daqui.

import { SCENARIOS as BUILTIN_SCENARIOS, COMMENTARY as BUILTIN_COMMENTARY } from './scenarios.js';
import type {
  AchievementDef,
  ActionMath,
  Attributes,
  AttributeKey,
  DraftState,
  EngineEvent,
  Experience,
  FeedKind,
  FeedLine,
  FullTimeSummary,
  MatchRuntime,
  MetaState,
  Opportunity,
  OpportunityAction,
  PositionKey,
  Resolution,
  ResultLetter,
  RunState,
  SeasonEndKind,
  SeasonEndSummary,
  Settings,
  SkillKey,
  Skills,
  StatKind,
  TierInfo,
  TierKey,
} from './types';

// ---------------------------------------------------------------- constantes

/** src/data_config.rs */
export const MATCH_DURATION_MINUTES = 90;
export const BASE_MATCH_RATING = 6;
export const MAX_MATCH_EVENTS = 5;
export const MATCHES_PER_SEASON = 5;
export const PROMOTION_POINT_TARGET = 10;
export const MINIMUM_RATING_THRESHOLD = 5;
export const BASE_MATCH_XP = 50;
export const COST_SKILL_UPGRADE = 100;
export const COST_ATTRIBUTE_UPGRADE = 200;
export const MAX_STAT_CAP = 5;
export const BASE_CREATION_POINT_POOL = 12;
export const WOD_TARGET_NUMBER = 8;
export const WOD_DICE_FACES = 10;
export const ATTRIBUTE_BASE_VALUE = 1;
export const SKILL_BASE_VALUE = 0;

export const ATTRIBUTES: [AttributeKey, string][] = [
  ['strength', 'Strength'],
  ['agility', 'Agility'],
  ['vision', 'Vision'],
  ['composure', 'Composure'],
];

export const SKILLS: [SkillKey, string][] = [
  ['shooting', 'Shooting'],
  ['dribbling', 'Dribbling'],
  ['passing', 'Passing'],
  ['tackling', 'Tackling'],
  ['positioning', 'Positioning'],
];

/** PlayerPosition::display_name() / description() */
export const POSITIONS: {
  key: PositionKey;
  code: string;
  name: string;
  desc: string;
}[] = [
  {
    key: 'Striker',
    code: 'ST',
    name: 'Striker',
    desc: 'Goalscoring spearhead. Focus on Strength, Shooting & Positioning.',
  },
  {
    key: 'Winger',
    code: 'WG',
    name: 'Winger',
    desc: 'Dynamic wide attacker. Focus on Agility, Dribbling & Passing.',
  },
  {
    key: 'Midfielder',
    code: 'MF',
    name: 'Midfielder',
    desc: 'Engine room orchestrator. Focus on Vision, Passing & Composure.',
  },
  {
    key: 'Defender',
    code: 'DF',
    name: 'Defender',
    desc: 'Backline guardian. Focus on Strength, Tackling & Positioning.',
  },
  {
    key: 'Goalkeeper',
    code: 'GK',
    name: 'Goalkeeper',
    desc: 'Last line of defense. Focus on Agility, Composure, Tackling & Positioning.',
  },
];

/** AchievementCatalog::default() — src/achievements.rs */
export const ACHIEVEMENTS: AchievementDef[] = [
  {
    id: 'div3_promotion',
    name: 'Promotion to Division 3',
    desc: 'Earn promotion by reaching 10+ points in a single campaign.',
    pts: 3,
    secret: false,
  },
  {
    id: 'first_win',
    name: 'First Blood',
    desc: 'Win your first competitive league fixture.',
    pts: 1,
    secret: false,
  },
  {
    id: 'masterclass',
    name: 'Pitch Masterclass',
    desc: 'Finish a match with a match rating of 9.0 or higher.',
    pts: 2,
    secret: false,
  },
  {
    id: 'clean_sheet',
    name: 'Fortress Wall',
    desc: 'Win a match without conceding a single goal (clean sheet).',
    pts: 2,
    secret: true,
  },
];

/** OutcomeTier — display_name / rating_impact / momentum_bonus / is_success */
export const TIERS: Record<TierKey, TierInfo> = {
  CS: { label: 'CRITICAL SUCCESS', impact: 1.5, mom: 1, ok: true, tone: 'good' },
  SS: { label: 'SOLID SUCCESS', impact: 1.0, mom: 0, ok: true, tone: 'good' },
  MS: {
    label: 'ALMOST FAILED · BARELY SUCCEEDED',
    impact: 0.5,
    mom: 0,
    ok: true,
    tone: 'warn',
  },
  MF: { label: 'MINOR FAILURE', impact: -0.5, mom: 0, ok: false, tone: 'warn' },
  SF: { label: 'CLEAR FAILURE', impact: -1.0, mom: 0, ok: false, tone: 'bad' },
  CF: { label: 'CRITICAL BLUNDER', impact: -1.5, mom: -1, ok: false, tone: 'bad' },
};

/** Opportunity::formatted_description() — linha de momentum quando não há lead-up. */
export const MOMENTUM_LINE: Record<TierKey, string> = {
  CS: '⚡ [MOMENTUM HIGH] Riding the high from your last brilliant play, your team surges forward with confidence!',
  SS: '👟 [IN POSSESSION] Building on solid play from your previous move, your team dictates the pace.',
  MS: '⚠️ [UNDER PRESSURE] Scrambling under heavy duress following the last contested touch...',
  MF: '🔄 [RECOVERY DUEL] Attempting to regain initiative after an incomplete sequence...',
  SF: '🛡️ [ON BACKFOOT] Under serious pressure after the opponent intercepted the previous play...',
  CF: '🔥 [DANGER ZONE] Desperation sets in after a costly blunder as the opponent presses their advantage!',
};

/** GameSpeed::tick_duration() */
export const SPEED_MS: Record<Settings['speed'], number> = {
  Slow: 1000,
  Normal: 500,
  Fast: 150,
  Instant: 15,
};
export const SPEED_ORDER: Settings['speed'][] = ['Slow', 'Normal', 'Fast', 'Instant'];
export const DICE_ORDER: Settings['dice'][] = ['off', 'short', 'full'];

export const STORAGE_KEYS = {
  run: 'roguefoot.run.v1',
  meta: 'roguefoot.meta.v1',
  settings: 'roguefoot.settings.v1',
} as const;

export const FEED_LIMIT = 70;

// ------------------------------------------------------------------ helpers

export type Rng = () => number;

export function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

/** Uma casa decimal — o rating sempre cai em múltiplos de 0.5. */
export function round1(v: number): number {
  return Math.round(v * 10) / 10;
}

export function average(list: number[]): number {
  return list.length ? list.reduce((a, b) => a + b, 0) / list.length : 0;
}

export function clone<T>(value: T): T {
  return typeof structuredClone === 'function'
    ? structuredClone(value)
    : (JSON.parse(JSON.stringify(value)) as T);
}

export function pickOne<T>(list: T[], rng: Rng = Math.random): T {
  return list[Math.floor(rng() * list.length)];
}

/** Atributos/skills como mapa indexável por string (o kind vem do caller). */
export function statBag(source: Attributes | Skills): Record<string, number> {
  return Object.fromEntries(Object.entries(source));
}

export function padMinute(minute: number): string {
  return `${String(minute).padStart(2, '0')}'`;
}

// ------------------------------------------------------- funções puras: dados

/** resolution.rs::roll_dice_pool — n dados de `faces` faces. */
export function rollPool(n: number, rng: Rng = Math.random, faces = WOD_DICE_FACES): number[] {
  const out: number[] = [];
  for (let i = 0; i < n; i++) out.push(1 + Math.floor(rng() * faces));
  return out;
}

export function countSuccesses(rolls: number[], targetNumber: number): number {
  return rolls.filter((v) => v >= targetNumber).length;
}

/** OutcomeTier::from_net_successes_with_shift — recebe o net já somado ao shift. */
export function tierOf(effectiveNet: number): TierKey {
  if (effectiveNet >= 3) return 'CS';
  if (effectiveNet >= 2) return 'SS';
  if (effectiveNet >= 1) return 'MS';
  if (effectiveNet <= -3) return 'CF';
  if (effectiveNet <= -2) return 'SF';
  return 'MF';
}

/** data_config.rs::point_cost_for_next_rank — o N-ésimo ponto custa N. */
export function costNext(value: number, base: number): number {
  if (value >= MAX_STAT_CAP) return Infinity;
  return value - base + 1;
}

/** data_config.rs::point_refund_for_previous_rank */
export function refundPrev(value: number, base: number): number {
  if (value <= base) return 0;
  return costNext(value - 1, base);
}

/** data_config.rs::xp_cost_for_stat — base_cost × target_level. */
export function xpCost(kind: StatKind, currentValue: number): number {
  const base = kind === 'attributes' ? COST_ATTRIBUTE_UPGRADE : COST_SKILL_UPGRADE;
  return base * (currentValue + 1);
}

/** progression.rs — BASE_MATCH_XP + round(rating.clamp(1,10) × 10). */
export function matchXp(rating: number): number {
  return BASE_MATCH_XP + Math.round(clamp(rating, 1, 10) * 10);
}

/** achievements.rs::total_bonus_creation_points */
export function bonusCreationPoints(unlocked: string[]): number {
  return ACHIEVEMENTS.filter((a) => unlocked.includes(a.id)).reduce((s, a) => s + a.pts, 0);
}

export function positionOf(key: PositionKey | null): (typeof POSITIONS)[number] {
  return POSITIONS.find((p) => p.key === key) ?? POSITIONS[0];
}

export interface MathContext {
  attributes: Attributes;
  skills: Skills;
  baselineNpcPool: number;
  momentum: number;
}

/**
 * OpportunityAction::calculate_player_dice_pool + calculate_player_target_number.
 * Pool do jogador: max(1, attr + skill + player_dice_modifier + momentum).
 * Pool do NPC: max(1, baseline_npc_pool + npc_pool_modifier).
 * TN: clamp(8 + tn_modifier + (skill 0 ? 1 : 0), 2, 10).
 */
export function actionMath(action: OpportunityAction, ctx: MathContext): ActionMath {
  const av = ctx.attributes[action.attribute.toLowerCase() as AttributeKey] ?? 0;
  const sv = ctx.skills[action.skill.toLowerCase() as SkillKey] ?? 0;
  const pool = Math.max(1, av + sv + action.player_dice_modifier + ctx.momentum);
  const npc = Math.max(1, ctx.baselineNpcPool + action.npc_pool_modifier);
  const tn = clamp(
    WOD_TARGET_NUMBER + action.player_target_number_modifier + (sv === 0 ? 1 : 0),
    2,
    10,
  );
  return { av, sv, pool, npc, tn };
}

/** OpportunityAction::is_unlocked — Vision + Positioning ≥ min_perception. */
export function isActionUnlocked(action: OpportunityAction, perception: number): boolean {
  return !action.is_hidden || perception >= action.min_perception;
}

export function perceptionOf(attributes: Attributes, skills: Skills): number {
  return attributes.vision + skills.positioning;
}

/** match_director.rs::simulate_precursor_leadup — devolve uma cópia ajustada. */
export function applyLeadup(opportunity: Opportunity, rng: Rng = Math.random): Opportunity {
  const opp = clone(opportunity);
  if (!opp.leadups || opp.leadups.length === 0) return opp;
  const leadup = pickOne(opp.leadups, rng);
  for (const adj of leadup.action_adjustments ?? []) {
    const action = opp.actions[adj.action_index];
    if (!action) continue;
    action.player_dice_modifier += adj.player_dice_delta;
    action.npc_pool_modifier += adj.npc_dice_delta;
    action.player_target_number_modifier += adj.target_number_delta;
    action.outcome_tier_shift += adj.tier_shift_delta;
    action.situational_modifier_tag = adj.reason_tag;
  }
  opp.simulated_leadup = leadup;
  return opp;
}

/** Opportunity::matches_player — posição permitida + min_shooting. */
export function opportunityFits(
  opportunity: Opportunity,
  position: PositionKey,
  skills: Skills,
): boolean {
  const positionOk =
    !opportunity.allowed_positions ||
    opportunity.allowed_positions.length === 0 ||
    opportunity.allowed_positions.includes(position);
  const shootingOk =
    opportunity.min_shooting == null || skills.shooting >= opportunity.min_shooting;
  return positionOk && shootingOk;
}

/** Sorteia um cenário elegível (cai no catálogo inteiro se nada casar). */
export function pickScenario(
  scenarios: Opportunity[],
  position: PositionKey,
  skills: Skills,
  rng: Rng = Math.random,
): Opportunity {
  const fits = scenarios.filter((o) => opportunityFits(o, position, skills));
  const source = fits.length ? fits : scenarios;
  const opp = clone(pickOne(source, rng));
  opp.is_chain_step = false;
  return opp;
}

/** match_director.rs::match_clock_system — minutos-gatilho sorteados em 1..max-1. */
export function triggerMinutes(
  count = MAX_MATCH_EVENTS,
  max = MATCH_DURATION_MINUTES,
  rng: Rng = Math.random,
): number[] {
  const pool: number[] = [];
  for (let i = 1; i < max; i++) pool.push(i);
  for (let i = pool.length - 1; i > 0; i--) {
    const j = Math.floor(rng() * (i + 1));
    [pool[i], pool[j]] = [pool[j], pool[i]];
  }
  return pool.slice(0, count).sort((a, b) => a - b);
}

export function messageFor(action: OpportunityAction, key: TierKey): string {
  if (TIERS[key].ok) {
    if (key === 'CS') return action.critical_success_msg ?? action.success_msg;
    if (key === 'MS') return action.minor_success_msg ?? action.success_msg;
    return action.success_msg;
  }
  if (key === 'CF') return action.critical_fail_msg ?? action.fail_msg;
  if (key === 'MF') return action.minor_fail_msg ?? action.fail_msg;
  return action.fail_msg;
}

/** next_step / critical_next_step — CS prefere o passo crítico. */
export function nextStepFor(action: OpportunityAction, key: TierKey): Opportunity | null {
  if (!TIERS[key].ok) return null;
  if (key === 'CS') return action.critical_next_step ?? action.next_step;
  return action.next_step;
}

export interface ResolveContext extends MathContext {
  rating: number;
  us: number;
  them: number;
  minute: number;
}

/**
 * Resolução completa de uma ação: rola os dois pools, aplica tier shift,
 * atualiza rating (clamp 1–10) e placar (eff ≥ 2 gol seu, eff ≤ -2 gol sofrido).
 */
export function resolve(
  action: OpportunityAction,
  ctx: ResolveContext,
  rng: Rng = Math.random,
): Resolution {
  const { av, sv, pool, npc, tn } = actionMath(action, ctx);
  const pr = rollPool(pool, rng);
  const nr = rollPool(npc, rng);
  const ps = countSuccesses(pr, tn);
  const ns = countSuccesses(nr, WOD_TARGET_NUMBER);
  const net = ps - ns;
  const eff = net + action.outcome_tier_shift;
  const key = tierOf(eff);
  const tier = TIERS[key];
  const oldRating = ctx.rating;
  const rating = clamp(oldRating + tier.impact, 1, 10);

  let us = ctx.us;
  let them = ctx.them;
  let goal: Resolution['goal'] = 0;
  if (eff >= 2) {
    us += 1;
    goal = 1;
  } else if (eff <= -2) {
    them += 1;
    goal = -1;
  }

  return {
    key,
    tier,
    msg: messageFor(action, key),
    goal,
    oldRating,
    rating,
    us,
    them,
    minute: ctx.minute,
    next: nextStepFor(action, key),
    pr,
    nr,
    ps,
    ns,
    net,
    eff,
    pool,
    npc,
    tn,
    av,
    sv,
    action,
  };
}

// ------------------------------------------------------------- estado inicial

export function emptyAttributes(): Attributes {
  return {
    strength: ATTRIBUTE_BASE_VALUE,
    agility: ATTRIBUTE_BASE_VALUE,
    vision: ATTRIBUTE_BASE_VALUE,
    composure: ATTRIBUTE_BASE_VALUE,
  };
}

export function emptySkills(): Skills {
  return {
    shooting: SKILL_BASE_VALUE,
    dribbling: SKILL_BASE_VALUE,
    passing: SKILL_BASE_VALUE,
    tackling: SKILL_BASE_VALUE,
    positioning: SKILL_BASE_VALUE,
  };
}

export function emptyMeta(): MetaState {
  return { unlocked: [], runs: 0, seasonsWon: 0, matchesPlayed: 0 };
}

export function defaultSettings(): Settings {
  return { speed: 'Normal', dice: 'short' };
}

// ------------------------------------------------------------------ storage

export interface StoragePort {
  get<T>(key: string): T | null;
  set(key: string, value: unknown): void;
  remove(key: string): void;
}

export const memoryStorage = (): StoragePort => {
  const bag = new Map<string, string>();
  return {
    get<T>(key: string): T | null {
      const raw = bag.get(key);
      return raw ? (JSON.parse(raw) as T) : null;
    },
    set(key, value) {
      bag.set(key, JSON.stringify(value));
    },
    remove(key) {
      bag.delete(key);
    },
  };
};

export const localStoragePort = (): StoragePort => ({
  get<T>(key: string): T | null {
    try {
      const raw = localStorage.getItem(key);
      return raw ? (JSON.parse(raw) as T) : null;
    } catch {
      return null;
    }
  },
  set(key, value) {
    try {
      localStorage.setItem(key, JSON.stringify(value));
    } catch {
      /* quota / modo privado: seguir sem salvar */
    }
  },
  remove(key) {
    try {
      localStorage.removeItem(key);
    } catch {
      /* idem */
    }
  },
});

// ------------------------------------------------------------------ o motor

export interface EngineOptions {
  rng?: Rng;
  storage?: StoragePort;
  scenarios?: Opportunity[];
  commentary?: string[];
  creationPoints?: number;
}

export class GameEngine {
  meta: MetaState = emptyMeta();
  run: RunState | null = null;
  draft: DraftState | null = null;
  match: MatchRuntime | null = null;
  result: Resolution | null = null;
  fullTime: FullTimeSummary | null = null;
  seasonEnd: SeasonEndSummary | null = null;
  settings: Settings = defaultSettings();
  /** Incrementa a cada mutação — é o snapshot que o React observa. */
  version = 0;

  private readonly rng: Rng;
  private readonly storage: StoragePort;
  private readonly scenarios: Opportunity[];
  private readonly commentary: string[];
  private readonly creationPoints: number;
  private readonly listeners = new Set<() => void>();
  private feedKey = 0;

  constructor(options: EngineOptions = {}) {
    this.rng = options.rng ?? Math.random;
    this.storage = options.storage ?? memoryStorage();
    this.scenarios = options.scenarios ?? BUILTIN_SCENARIOS;
    this.commentary = options.commentary ?? BUILTIN_COMMENTARY;
    this.creationPoints = options.creationPoints ?? BASE_CREATION_POINT_POOL;
  }

  // -- observabilidade -------------------------------------------------------

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getVersion = (): number => this.version;

  private touch(): void {
    this.version += 1;
    for (const listener of this.listeners) listener();
  }

  // -- persistência ----------------------------------------------------------

  hydrate(): void {
    this.meta = this.storage.get<MetaState>(STORAGE_KEYS.meta) ?? emptyMeta();
    this.run = this.storage.get<RunState>(STORAGE_KEYS.run);
    this.settings = this.storage.get<Settings>(STORAGE_KEYS.settings) ?? defaultSettings();
    this.touch();
  }

  private saveRun(): void {
    if (this.run) this.storage.set(STORAGE_KEYS.run, this.run);
  }

  private saveMeta(): void {
    this.storage.set(STORAGE_KEYS.meta, this.meta);
  }

  private saveSettings(): void {
    this.storage.set(STORAGE_KEYS.settings, this.settings);
  }

  // -- consultas -------------------------------------------------------------

  get hasSave(): boolean {
    return this.run !== null;
  }

  get bonusPoints(): number {
    return bonusCreationPoints(this.meta.unlocked);
  }

  get unlockedCount(): number {
    return ACHIEVEMENTS.filter((a) => this.meta.unlocked.includes(a.id)).length;
  }

  get startingPool(): number {
    return this.creationPoints + this.bonusPoints;
  }

  averageRating(): number {
    return this.run ? average(this.run.season.player_ratings_history) : 0;
  }

  perception(): number {
    return this.run ? perceptionOf(this.run.attributes, this.run.skills) : 0;
  }

  mathFor(action: OpportunityAction): ActionMath {
    const run = this.run;
    const match = this.match;
    if (!run || !match || !match.opp) {
      throw new Error('actionMath sem partida em andamento');
    }
    return actionMath(action, {
      attributes: run.attributes,
      skills: run.skills,
      baselineNpcPool: match.opp.baseline_npc_pool,
      momentum: match.momentum,
    });
  }

  // -- criação de personagem -------------------------------------------------

  newDraft(): void {
    const pool = this.startingPool;
    this.draft = {
      position: null,
      attributes: emptyAttributes(),
      skills: emptySkills(),
      pool,
      left: pool,
    };
    this.touch();
  }

  setDraftPosition(position: PositionKey): void {
    if (!this.draft) this.newDraft();
    this.draft = { ...this.draft!, position };
    this.touch();
  }

  bump(kind: StatKind, key: string, direction: 1 | -1): void {
    const draft = this.draft;
    if (!draft) return;
    const base = kind === 'attributes' ? ATTRIBUTE_BASE_VALUE : SKILL_BASE_VALUE;
    const bag = statBag(draft[kind]);
    const value = bag[key];
    let left = draft.left;

    if (direction > 0) {
      const cost = costNext(value, base);
      if (value >= MAX_STAT_CAP || cost > left) return;
      bag[key] = value + 1;
      left -= cost;
    } else {
      if (value <= base) return;
      left += refundPrev(value, base);
      bag[key] = value - 1;
    }

    this.draft = { ...draft, [kind]: bag, left } as DraftState;
    this.touch();
  }

  resetDraft(): void {
    if (!this.draft) return;
    this.draft = {
      ...this.draft,
      attributes: emptyAttributes(),
      skills: emptySkills(),
      left: this.draft.pool,
    };
    this.touch();
  }

  /** Fecha a criação e abre a run. Devolve false se não houver posição. */
  finalizeDraft(): boolean {
    const draft = this.draft;
    if (!draft || !draft.position) return false;
    const experience: Experience = { current_xp: 0, career_total_xp: 0 };
    this.run = {
      position: draft.position,
      attributes: { ...draft.attributes },
      skills: { ...draft.skills },
      experience,
      season: {
        current_match_day: 0,
        team_points: 0,
        team_wins: 0,
        team_draws: 0,
        team_losses: 0,
        player_ratings_history: [],
        results: [],
      },
    };
    this.meta = { ...this.meta, runs: this.meta.runs + 1 };
    this.draft = null;
    this.seasonEnd = null;
    this.saveMeta();
    this.saveRun();
    this.touch();
    return true;
  }

  // -- hub / portões de temporada -------------------------------------------

  /**
   * Entrada no hub. season.rs: demissão com média < 5.0 (≥ 1 partida) e fim de
   * temporada em 5 partidas — promoção com ≥ 10 pontos.
   */
  enterHub(): EngineEvent {
    const run = this.run;
    if (!run) return { type: 'noop' };
    const season = run.season;
    const played = season.current_match_day;
    const avg = average(season.player_ratings_history);

    if (played > 0 && avg < MINIMUM_RATING_THRESHOLD) return this.finishSeason('fired', avg);
    if (played >= MATCHES_PER_SEASON) {
      return this.finishSeason(
        season.team_points >= PROMOTION_POINT_TARGET ? 'promoted' : 'missed',
        avg,
      );
    }

    this.match = null;
    this.result = null;
    this.fullTime = null;
    this.touch();
    return { type: 'noop' };
  }

  private finishSeason(kind: SeasonEndKind, avg: number): EngineEvent {
    const run = this.run!;
    const season = run.season;
    const unlocked = [...this.meta.unlocked];
    let seasonsWon = this.meta.seasonsWon;

    if (kind === 'promoted') {
      seasonsWon += 1;
      if (!unlocked.includes('div3_promotion')) unlocked.push('div3_promotion');
    }
    this.meta = { ...this.meta, unlocked, seasonsWon };
    this.saveMeta();
    this.storage.remove(STORAGE_KEYS.run);

    const body =
      kind === 'promoted'
        ? 'Your performances dragged the squad over the line. Division 3 football next season — and the bonus creation points are yours to keep.'
        : kind === 'fired'
          ? "Your average match rating fell below the board's minimum of 5.0. The club has terminated your contract mid-campaign."
          : 'The campaign is over and the club fell short of the promotion places. The board keeps you on, but the run ends here.';

    const summary: SeasonEndSummary = {
      kind,
      title:
        kind === 'promoted'
          ? '🏆 PROMOTED TO DIVISION 3'
          : kind === 'fired'
            ? '💀 CONTRACT TERMINATED'
            : '❌ PROMOTION MISSED',
      body,
      stats: [
        { label: 'POINTS', value: `${season.team_points} / ${PROMOTION_POINT_TARGET}` },
        {
          label: 'RECORD',
          value: `${season.team_wins}W ${season.team_draws}D ${season.team_losses}L`,
        },
        { label: 'AVG RATING', value: round1(avg).toFixed(1) },
        {
          label: 'MATCHES',
          value: `${season.current_match_day} / ${MATCHES_PER_SEASON}`,
        },
      ],
    };

    this.run = null;
    this.match = null;
    this.result = null;
    this.fullTime = null;
    this.seasonEnd = summary;
    this.touch();
    return { type: 'season_end', summary };
  }

  // -- treino ----------------------------------------------------------------

  /** progression.rs — gasta XP para subir um ponto (custo base × nível alvo). */
  train(kind: StatKind, key: string, label: string): EngineEvent {
    const run = this.run;
    if (!run) return { type: 'noop' };
    const bag = statBag(run[kind]);
    const value = bag[key];

    if (value >= MAX_STAT_CAP) {
      return {
        type: 'training',
        ok: false,
        message: `${label} is already at the maximum cap (5).`,
      };
    }
    const cost = xpCost(kind, value);
    if (run.experience.current_xp < cost) {
      return {
        type: 'training',
        ok: false,
        message: `Not enough XP — ${label} +1 costs ${cost} XP.`,
      };
    }

    bag[key] = value + 1;
    this.run = {
      ...run,
      [kind]: bag,
      experience: { ...run.experience, current_xp: run.experience.current_xp - cost },
    } as RunState;
    this.saveRun();
    this.touch();
    return {
      type: 'training',
      ok: true,
      message: `✅ ${label} raised to ${value + 1} for ${cost} XP.`,
    };
  }

  // -- partida ---------------------------------------------------------------

  private line(min: string, text: string, kind: FeedKind): FeedLine {
    this.feedKey += 1;
    return { k: this.feedKey, min, text, kind };
  }

  kickoff(): void {
    const run = this.run;
    if (!run) return;
    this.match = {
      minute: 0,
      us: 0,
      them: 0,
      rating: BASE_MATCH_RATING,
      momentum: 0,
      lastTier: null,
      chain: 0,
      active: true,
      triggers: triggerMinutes(MAX_MATCH_EVENTS, MATCH_DURATION_MINUTES, this.rng),
      opp: null,
      feed: [
        this.line(
          "00'",
          `KICKOFF — match ${run.season.current_match_day + 1} of ${MATCHES_PER_SEASON} is underway.`,
          'event',
        ),
      ],
    };
    this.result = null;
    this.fullTime = null;
    this.touch();
  }

  /** Deve o relógio estar correndo? (nada de timer com decisão na tela). */
  get clockRunning(): boolean {
    const m = this.match;
    return !!m && m.active && !m.opp && !this.result;
  }

  /** Avança um minuto. Devolve o evento resultante. */
  tick(): EngineEvent {
    const match = this.match;
    const run = this.run;
    if (!match || !run || !match.active || match.opp || this.result) return { type: 'noop' };

    match.minute += 1;
    match.feed = [
      ...match.feed,
      this.line(padMinute(match.minute), pickOne(this.commentary, this.rng), 'clock'),
    ].slice(-FEED_LIMIT);

    if (match.triggers.includes(match.minute)) {
      match.triggers = match.triggers.filter((x) => x !== match.minute);
      const opportunity = applyLeadup(
        pickScenario(this.scenarios, run.position, run.skills, this.rng),
        this.rng,
      );
      match.opp = opportunity;
      this.touch();
      return { type: 'opportunity', minute: match.minute, opportunity };
    }

    if (match.minute >= MATCH_DURATION_MINUTES) {
      return this.closeMatch();
    }

    this.touch();
    return { type: 'minute', minute: match.minute };
  }

  /** Resolve a n-ésima ação da oportunidade ativa. */
  choose(index: number): EngineEvent {
    const match = this.match;
    const run = this.run;
    if (!match || !run || !match.opp || this.result) return { type: 'noop' };
    const action = match.opp.actions[index];
    if (!action) return { type: 'noop' };

    const resolution = resolve(
      action,
      {
        attributes: run.attributes,
        skills: run.skills,
        baselineNpcPool: match.opp.baseline_npc_pool,
        momentum: match.momentum,
        rating: match.rating,
        us: match.us,
        them: match.them,
        minute: match.minute,
      },
      this.rng,
    );

    match.us = resolution.us;
    match.them = resolution.them;
    match.rating = resolution.rating;
    match.momentum = resolution.tier.mom;
    match.lastTier = resolution.key;
    match.opp = null;
    this.result = resolution;
    this.touch();
    return { type: 'resolution', resolution };
  }

  /** Fecha o card de resolução: encadeia, encerra ou volta a correr o relógio. */
  advance(): EngineEvent {
    const result = this.result;
    const match = this.match;
    if (!result || !match) return { type: 'noop' };

    const kind: FeedKind =
      result.tier.tone === 'good' ? 'good' : result.tier.tone === 'bad' ? 'bad' : 'event';
    const feed = [
      ...match.feed,
      this.line(padMinute(result.minute), `${result.tier.label} — ${result.msg}`, kind),
    ];
    if (result.goal === 1) {
      feed.push(
        this.line(
          padMinute(result.minute),
          `GOAL! Your team leads the move — ${result.us}–${result.them}.`,
          'goal',
        ),
      );
    }
    if (result.goal === -1) {
      feed.push(
        this.line(
          padMinute(result.minute),
          `CONCEDED! Opponent scores — ${result.us}–${result.them}.`,
          'bad',
        ),
      );
    }
    match.feed = feed.slice(-FEED_LIMIT);
    this.result = null;

    if (result.next) {
      match.chain += 1;
      const step = clone(result.next);
      step.is_chain_step = true;
      step.chain_step_index = match.chain;
      const opportunity = applyLeadup(step, this.rng);
      match.opp = opportunity;
      this.touch();
      return { type: 'chain', opportunity };
    }

    match.chain = 0;
    if (match.minute >= MATCH_DURATION_MINUTES) return this.closeMatch();

    this.touch();
    return { type: 'minute', minute: match.minute };
  }

  private closeMatch(): EngineEvent {
    const match = this.match!;
    const run = this.run!;
    match.active = false;
    match.feed = [...match.feed, this.line("90'", 'FULL TIME.', 'event')].slice(-FEED_LIMIT);

    const rating = round1(match.rating);
    const xp = matchXp(match.rating);
    const season = { ...run.season };

    let res: ResultLetter;
    let points: number;
    if (match.us > match.them) {
      season.team_wins += 1;
      season.team_points += 3;
      res = 'W';
      points = 3;
    } else if (match.us === match.them) {
      season.team_draws += 1;
      season.team_points += 1;
      res = 'D';
      points = 1;
    } else {
      season.team_losses += 1;
      res = 'L';
      points = 0;
    }
    season.player_ratings_history = [...season.player_ratings_history, rating];
    season.results = [...season.results, { r: res, rating, us: match.us, them: match.them }];
    season.current_match_day += 1;

    this.run = {
      ...run,
      experience: {
        current_xp: run.experience.current_xp + xp,
        career_total_xp: run.experience.career_total_xp + xp,
      },
      season,
    };

    const unlocked = [...this.meta.unlocked];
    const unlocks: AchievementDef[] = [];
    const unlock = (id: string) => {
      if (unlocked.includes(id)) return;
      unlocked.push(id);
      const def = ACHIEVEMENTS.find((a) => a.id === id);
      if (def) unlocks.push(def);
    };
    if (res === 'W') {
      unlock('first_win');
      if (match.them === 0) unlock('clean_sheet');
    }
    if (rating >= 9) unlock('masterclass');

    this.meta = {
      ...this.meta,
      matchesPlayed: this.meta.matchesPlayed + 1,
      unlocked,
    };
    this.saveMeta();
    this.saveRun();

    const summary: FullTimeSummary = {
      score: `${match.us} – ${match.them}`,
      res,
      rating,
      xp,
      points,
      unlocks,
      result:
        res === 'W'
          ? '🏆 VICTORY — all three points secured.'
          : res === 'D'
            ? '⚖ DRAW — a point shared.'
            : '❌ DEFEAT — nothing to show for it.',
    };
    this.result = null;
    this.fullTime = summary;
    this.touch();
    return { type: 'full_time', summary };
  }

  // -- configurações ---------------------------------------------------------

  cycleSpeed(): void {
    const i = SPEED_ORDER.indexOf(this.settings.speed);
    this.settings = { ...this.settings, speed: SPEED_ORDER[(i + 1) % SPEED_ORDER.length] };
    this.saveSettings();
    this.touch();
  }

  cycleDice(): void {
    const i = DICE_ORDER.indexOf(this.settings.dice);
    this.settings = { ...this.settings, dice: DICE_ORDER[(i + 1) % DICE_ORDER.length] };
    this.saveSettings();
    this.touch();
  }

  get tickMs(): number {
    return SPEED_MS[this.settings.speed] ?? SPEED_MS.Normal;
  }

  resetCareer(): void {
    this.storage.remove(STORAGE_KEYS.run);
    this.storage.remove(STORAGE_KEYS.meta);
    this.meta = emptyMeta();
    this.run = null;
    this.draft = null;
    this.match = null;
    this.result = null;
    this.fullTime = null;
    this.seasonEnd = null;
    this.touch();
  }
}
