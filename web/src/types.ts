// Tipos espelhando as structs do Rust (src/data_config.rs, src/match_director.rs,
// src/season.rs, src/persistence.rs). O Rust é a fonte da verdade das regras.

export type PositionKey =
  | 'Striker'
  | 'Winger'
  | 'Midfielder'
  | 'Defender'
  | 'Goalkeeper';

export type AttributeName = 'Strength' | 'Agility' | 'Vision' | 'Composure';
export type SkillName =
  | 'Shooting'
  | 'Dribbling'
  | 'Passing'
  | 'Tackling'
  | 'Positioning';

export type AttributeKey = 'strength' | 'agility' | 'vision' | 'composure';
export type SkillKey =
  | 'shooting'
  | 'dribbling'
  | 'passing'
  | 'tackling'
  | 'positioning';

export type StatKind = 'attributes' | 'skills';

/** OutcomeTier do Rust, encurtado. */
export type TierKey = 'CS' | 'SS' | 'MS' | 'MF' | 'SF' | 'CF';

export type TierTone = 'good' | 'warn' | 'bad';

export interface TierInfo {
  /** OutcomeTier::display_name() */
  label: string;
  /** OutcomeTier::rating_impact() */
  impact: number;
  /** OutcomeTier::momentum_bonus() */
  mom: number;
  /** OutcomeTier::is_success() */
  ok: boolean;
  tone: TierTone;
}

// ---------- dados de cenário (gerados a partir do Rust) ----------

export interface PrecursorActionAdjustment {
  action_index: number;
  player_dice_delta: number;
  npc_dice_delta: number;
  target_number_delta: number;
  tier_shift_delta: number;
  reason_tag: string;
}

export interface PrecursorLeadup {
  id: string;
  title: string;
  narrative: string;
  action_adjustments: PrecursorActionAdjustment[];
}

export interface OpportunityAction {
  text: string;
  attribute: AttributeName;
  skill: SkillName;
  npc_pool_modifier: number;
  player_dice_modifier: number;
  player_target_number_modifier: number;
  outcome_tier_shift: number;
  situational_modifier_tag: string | null;
  is_hidden: boolean;
  min_perception: number;
  tactical_tag: string | null;
  success_msg: string;
  critical_success_msg: string | null;
  minor_success_msg: string | null;
  fail_msg: string;
  critical_fail_msg: string | null;
  minor_fail_msg: string | null;
  next_step: Opportunity | null;
  critical_next_step: Opportunity | null;
}

export interface Opportunity {
  id: string;
  title: string;
  description: string;
  allowed_positions: PositionKey[];
  baseline_npc_pool: number;
  context_preamble: string | null;
  is_chain_step: boolean;
  chain_step_index: number;
  min_shooting: number | null;
  simulated_leadup: PrecursorLeadup | null;
  leadups: PrecursorLeadup[];
  actions: OpportunityAction[];
}

// ---------- estado ----------

export interface Attributes {
  strength: number;
  agility: number;
  vision: number;
  composure: number;
}

export interface Skills {
  shooting: number;
  dribbling: number;
  passing: number;
  tackling: number;
  positioning: number;
}

export interface Experience {
  current_xp: number;
  career_total_xp: number;
}

export type ResultLetter = 'W' | 'D' | 'L';

/** Adição do frontend (não existe no SaveData do Rust): pips do calendário. */
export interface FixtureResult {
  r: ResultLetter;
  rating: number;
  us: number;
  them: number;
}

export interface SeasonState {
  current_match_day: number;
  team_points: number;
  team_wins: number;
  team_draws: number;
  team_losses: number;
  player_ratings_history: number[];
  results: FixtureResult[];
}

/** Espelha o SaveData de src/persistence.rs. */
export interface RunState {
  position: PositionKey;
  attributes: Attributes;
  skills: Skills;
  experience: Experience;
  season: SeasonState;
}

/** Espelha o MetaProfile de src/achievements.rs. */
export interface MetaState {
  unlocked: string[];
  runs: number;
  seasonsWon: number;
  matchesPlayed: number;
}

export interface DraftState {
  position: PositionKey | null;
  attributes: Attributes;
  skills: Skills;
  pool: number;
  left: number;
}

export type FeedKind = 'clock' | 'event' | 'good' | 'bad' | 'goal';

export interface FeedLine {
  k: number;
  min: string;
  text: string;
  kind: FeedKind;
}

export interface MatchRuntime {
  minute: number;
  us: number;
  them: number;
  rating: number;
  momentum: number;
  lastTier: TierKey | null;
  chain: number;
  active: boolean;
  triggers: number[];
  opp: Opportunity | null;
  feed: FeedLine[];
}

export interface ActionMath {
  av: number;
  sv: number;
  pool: number;
  npc: number;
  tn: number;
}

export interface Resolution {
  key: TierKey;
  tier: TierInfo;
  msg: string;
  /** 1 = gol seu, -1 = gol sofrido, 0 = nada */
  goal: 0 | 1 | -1;
  oldRating: number;
  rating: number;
  us: number;
  them: number;
  minute: number;
  next: Opportunity | null;
  pr: number[];
  nr: number[];
  ps: number;
  ns: number;
  net: number;
  eff: number;
  pool: number;
  npc: number;
  tn: number;
  av: number;
  sv: number;
  action: OpportunityAction;
}

export interface AchievementDef {
  id: string;
  name: string;
  desc: string;
  pts: number;
  secret: boolean;
}

export interface FullTimeSummary {
  score: string;
  res: ResultLetter;
  rating: number;
  xp: number;
  points: number;
  unlocks: AchievementDef[];
  result: string;
}

export type SeasonEndKind = 'promoted' | 'fired' | 'missed';

export interface SeasonEndSummary {
  kind: SeasonEndKind;
  title: string;
  body: string;
  stats: { label: string; value: string }[];
}

export type GameSpeed = 'Slow' | 'Normal' | 'Fast' | 'Instant';
export type DiceDetail = 'off' | 'short' | 'full';

export interface Settings {
  speed: GameSpeed;
  dice: DiceDetail;
}

export type Screen =
  | 'menu'
  | 'pos'
  | 'stats'
  | 'hub'
  | 'train'
  | 'match'
  | 'full'
  | 'end'
  | 'trophy'
  | 'settings';

// ---------- eventos devolvidos pelo motor ----------

export type EngineEvent =
  | { type: 'minute'; minute: number }
  | { type: 'opportunity'; minute: number; opportunity: Opportunity }
  | { type: 'resolution'; resolution: Resolution }
  | { type: 'chain'; opportunity: Opportunity }
  | { type: 'full_time'; summary: FullTimeSummary }
  | { type: 'season_end'; summary: SeasonEndSummary }
  | { type: 'training'; ok: boolean; message: string }
  | { type: 'noop' };
