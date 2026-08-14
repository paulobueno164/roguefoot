//! Estado do jogo no navegador.
//!
//! Não há regra de jogo definida aqui. Dados de dado, tiers, custos, XP,
//! pontuação da temporada e conquistas vêm todos do crate `football_roguelike`
//! — o mesmo que roda no terminal. Este módulo só orquestra: guarda o estado da
//! sessão, decide quando chamar cada função e formata o que a UI mostra.

use football_roguelike::achievements::{Achievement, AchievementCatalog, MetaProfile};
use football_roguelike::data_config::{
    point_cost_for_next_rank, point_refund_for_previous_rank, AttributeType, Attributes,
    Experience, GameConfig, GameSpeed, OutcomeTier, PlayerPosition, SkillType, Skills,
    ATTRIBUTE_BASE_VALUE, MAX_STAT_CAP, SKILL_BASE_VALUE,
};
use football_roguelike::match_director::{
    build_default_scenarios, pick_scenario, simulate_precursor_leadup, Opportunity,
    OpportunityAction, BACKGROUND_COMMENTARY,
};
use football_roguelike::match_state::MatchState;
use football_roguelike::outcome_translator::apply_resolution_to_match;
use football_roguelike::persistence::SaveData;
use football_roguelike::progression::{match_xp_reward, try_upgrade_stat, UpgradeTarget};
use football_roguelike::resolution::roll_dice_pool;
use football_roguelike::season::SeasonState;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use crate::storage;

pub const STORAGE_RUN: &str = "roguefoot.run.v1";
pub const STORAGE_META: &str = "roguefoot.meta.v1";
pub const STORAGE_SETTINGS: &str = "roguefoot.settings.v1";

/// Quantas linhas do feed ficam vivas no DOM.
pub const FEED_LIMIT: usize = 70;

// --------------------------------------------------------------------- telas

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Position,
    Draft,
    Hub,
    Training,
    Match,
    FullTime,
    SeasonEnd,
    Trophy,
    Settings,
}

// ------------------------------------------------------------ estado salvo

/// Resultado de uma partida, guardado só para desenhar os pips do calendário.
/// É o único campo que o frontend acrescenta ao `SaveData` do jogo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MatchResult {
    pub letter: char,
    pub rating: f32,
    pub us: u8,
    pub them: u8,
}

/// Campanha em andamento: o `SaveData` do jogo mais o histórico de placares.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    #[serde(flatten)]
    pub save: SaveData,
    #[serde(default)]
    pub results: Vec<MatchResult>,
}

impl Run {
    pub fn new(position: PlayerPosition, attributes: Attributes, skills: Skills) -> Self {
        Self {
            save: SaveData::new(
                position,
                attributes,
                skills,
                Experience::default(),
                SeasonState::default(),
            ),
            results: Vec::new(),
        }
    }
}

/// Quanto detalhe de dados aparece na tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DiceDetail {
    Off,
    #[default]
    Short,
    Full,
}

impl DiceDetail {
    pub fn label(&self) -> &'static str {
        match self {
            DiceDetail::Off => "Hidden",
            DiceDetail::Short => "Pools only",
            DiceDetail::Full => "Full breakdown",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            DiceDetail::Off => DiceDetail::Short,
            DiceDetail::Short => DiceDetail::Full,
            DiceDetail::Full => DiceDetail::Off,
        }
    }

    pub fn shows_pools(&self) -> bool {
        !matches!(self, DiceDetail::Off)
    }

    pub fn shows_rolls(&self) -> bool {
        matches!(self, DiceDetail::Full)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub speed: GameSpeed,
    #[serde(default)]
    pub dice: DiceDetail,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            speed: GameSpeed::Normal,
            dice: DiceDetail::Short,
        }
    }
}

// ------------------------------------------------------------------- partida

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedKind {
    Clock,
    Event,
    Good,
    Bad,
    Goal,
}

impl FeedKind {
    pub fn css(&self) -> &'static str {
        match self {
            FeedKind::Clock => "rf-feed-clock",
            FeedKind::Event => "rf-feed-text rf-feed-event",
            FeedKind::Good => "rf-feed-text rf-feed-good",
            FeedKind::Bad => "rf-feed-text rf-feed-bad",
            FeedKind::Goal => "rf-feed-text rf-feed-goal",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedLine {
    pub key: u64,
    pub minute: String,
    pub text: String,
    pub kind: FeedKind,
}

/// Partida em andamento. O placar, o relógio, o rating e o momentum moram no
/// `MatchState` do jogo — os campos daqui são só o que a tela precisa a mais.
#[derive(Debug, Clone)]
pub struct MatchRuntime {
    pub state: MatchState,
    pub triggers: Vec<u8>,
    pub opportunity: Option<Opportunity>,
    pub feed: Vec<FeedLine>,
    pub chain: u8,
}

/// Números de uma ação, prontos para a tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionMath {
    pub attr_val: u8,
    pub skill_val: u8,
    pub player_pool: u8,
    pub npc_pool: u8,
    pub target_number: u8,
}

/// Uma jogada resolvida, com os dados abertos para o cartão de resultado.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolution {
    pub tier: OutcomeTier,
    pub message: String,
    /// 1 = gol seu, -1 = gol sofrido, 0 = nada.
    pub goal: i8,
    pub old_rating: f32,
    pub rating: f32,
    pub us: u8,
    pub them: u8,
    pub minute: u8,
    pub next_step: Option<Opportunity>,
    pub player_rolls: Vec<u8>,
    pub npc_rolls: Vec<u8>,
    pub player_successes: u8,
    pub npc_successes: u8,
    pub net: i32,
    pub effective_net: i32,
    pub tier_shift: i8,
    pub math: ActionMath,
    pub action_text: String,
    pub attribute: AttributeType,
    pub skill: SkillType,
}

#[derive(Debug, Clone)]
pub struct FullTimeSummary {
    pub us: u8,
    pub them: u8,
    pub letter: char,
    pub rating: f32,
    pub xp: u16,
    pub points: u8,
    pub headline: String,
    pub unlocks: Vec<Achievement>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeasonEndKind {
    Promoted,
    Fired,
    Missed,
}

#[derive(Debug, Clone)]
pub struct SeasonEndSummary {
    pub kind: SeasonEndKind,
    pub title: String,
    pub body: String,
    pub stats: Vec<(String, String)>,
}

/// Rascunho da criação de personagem.
#[derive(Debug, Clone)]
pub struct Draft {
    pub position: Option<PlayerPosition>,
    pub attributes: Attributes,
    pub skills: Skills,
    pub pool: u16,
    pub left: u16,
}

// -------------------------------------------------------------------- o jogo

pub struct Game {
    pub config: GameConfig,
    pub catalog: AchievementCatalog,
    pub scenarios: Vec<Opportunity>,
    pub meta: MetaProfile,
    pub run: Option<Run>,
    pub draft: Option<Draft>,
    pub match_rt: Option<MatchRuntime>,
    pub result: Option<Resolution>,
    pub full_time: Option<FullTimeSummary>,
    pub season_end: Option<SeasonEndSummary>,
    pub settings: Settings,
    pub screen: Screen,
    /// Para onde o troféu/configurações voltam: menu principal ou hub.
    pub overlay_back: Screen,
    pub confirm_reset: bool,
    pub training_message: Option<(bool, String)>,
    feed_key: u64,
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    pub fn new() -> Self {
        Self {
            config: GameConfig::default(),
            catalog: AchievementCatalog::default(),
            scenarios: build_default_scenarios(),
            meta: MetaProfile::default(),
            run: None,
            draft: None,
            match_rt: None,
            result: None,
            full_time: None,
            season_end: None,
            settings: Settings::default(),
            screen: Screen::Menu,
            overlay_back: Screen::Menu,
            confirm_reset: false,
            training_message: None,
            feed_key: 0,
        }
    }

    /// Lê o que estiver no `localStorage`. Chave corrompida é tratada como vazia.
    pub fn hydrate(&mut self) {
        self.meta = storage::load(STORAGE_META).unwrap_or_default();
        self.run = storage::load(STORAGE_RUN);
        self.settings = storage::load(STORAGE_SETTINGS).unwrap_or_default();
        self.config.game_speed = self.settings.speed;
        self.config.show_dice_modifiers = self.settings.dice.shows_pools();
    }

    fn save_run(&self) {
        if let Some(run) = &self.run {
            storage::save(STORAGE_RUN, run);
        }
    }

    fn save_meta(&self) {
        storage::save(STORAGE_META, &self.meta);
    }

    fn save_settings(&self) {
        storage::save(STORAGE_SETTINGS, &self.settings);
    }

    // -- consultas ------------------------------------------------------------

    pub fn has_save(&self) -> bool {
        self.run.is_some()
    }

    pub fn bonus_points(&self) -> u16 {
        self.meta.total_bonus_creation_points(&self.catalog)
    }

    pub fn unlocked_count(&self) -> usize {
        self.catalog
            .achievements
            .iter()
            .filter(|a| self.meta.is_unlocked(&a.id))
            .count()
    }

    pub fn starting_pool(&self) -> u16 {
        self.config.creation_point_pool + self.bonus_points()
    }

    /// Percepção tática: Vision + Positioning (`OpportunityAction::is_unlocked`).
    pub fn perception(&self) -> u8 {
        self.run
            .as_ref()
            .map(|r| r.save.attributes.vision + r.save.skills.positioning)
            .unwrap_or(0)
    }

    /// Números de uma ação da oportunidade ativa.
    pub fn math_for(&self, action: &OpportunityAction) -> ActionMath {
        let (attrs, skills) = match &self.run {
            Some(run) => (run.save.attributes, run.save.skills),
            None => (Attributes::default(), Skills::default()),
        };
        let (baseline, bonus) = match &self.match_rt {
            Some(rt) => (
                rt.opportunity
                    .as_ref()
                    .map(|o| o.baseline_npc_pool)
                    .unwrap_or(0),
                rt.state.bonus_player_dice_next,
            ),
            None => (0, 0),
        };
        let attr_val = attrs.get(action.attribute);
        let skill_val = skills.get(action.skill);

        ActionMath {
            attr_val,
            skill_val,
            player_pool: action.calculate_player_dice_pool(attr_val, skill_val, bonus),
            npc_pool: action.calculate_npc_dice_pool(baseline),
            target_number: action
                .calculate_player_target_number(self.config.wod_target_number, skill_val),
        }
    }

    // -- criação de personagem ------------------------------------------------

    pub fn new_draft(&mut self) {
        let pool = self.starting_pool();
        self.draft = Some(Draft {
            position: None,
            attributes: Attributes::default(),
            skills: Skills::default(),
            pool,
            left: pool,
        });
    }

    pub fn set_draft_position(&mut self, position: PlayerPosition) {
        if self.draft.is_none() {
            self.new_draft();
        }
        if let Some(draft) = &mut self.draft {
            draft.position = Some(position);
        }
    }

    /// Sobe ou desce um ponto no rascunho, cobrando/devolvendo pelo custo
    /// progressivo do jogo (o N-ésimo ponto custa N).
    pub fn bump(&mut self, target: UpgradeTarget, up: bool) {
        let Some(draft) = &mut self.draft else {
            return;
        };
        let (value, base) = match target {
            UpgradeTarget::Attribute(attr) => (draft.attributes.get(attr), ATTRIBUTE_BASE_VALUE),
            UpgradeTarget::Skill(skill) => (draft.skills.get(skill), SKILL_BASE_VALUE),
        };

        if up {
            let cost = point_cost_for_next_rank(value, base);
            if value >= MAX_STAT_CAP || cost > draft.left {
                return;
            }
            match target {
                UpgradeTarget::Attribute(attr) => {
                    let _ = draft.attributes.try_increment(attr);
                }
                UpgradeTarget::Skill(skill) => {
                    let _ = draft.skills.try_increment(skill);
                }
            }
            draft.left -= cost;
        } else {
            if value <= base {
                return;
            }
            draft.left += point_refund_for_previous_rank(value, base);
            match target {
                UpgradeTarget::Attribute(attr) => draft.attributes.set(attr, value - 1),
                UpgradeTarget::Skill(skill) => draft.skills.set(skill, value - 1),
            }
        }
    }

    pub fn reset_draft(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.attributes = Attributes::default();
            draft.skills = Skills::default();
            draft.left = draft.pool;
        }
    }

    /// Fecha a criação e abre a campanha. `false` se ainda não há posição.
    pub fn finalize_draft(&mut self) -> bool {
        let Some(draft) = self.draft.clone() else {
            return false;
        };
        let Some(position) = draft.position else {
            return false;
        };

        self.run = Some(Run::new(position, draft.attributes, draft.skills));
        self.meta.career_runs_started = self.meta.career_runs_started.saturating_add(1);
        self.draft = None;
        self.season_end = None;
        self.save_meta();
        self.save_run();
        true
    }

    // -- hub e portões de temporada -------------------------------------------

    /// Entrada no hub. Antes de mostrar o menu, aplica os dois portões do jogo:
    /// demissão com média abaixo do mínimo e fim de temporada em 5 partidas.
    pub fn enter_hub(&mut self) {
        let Some(run) = &self.run else {
            self.screen = Screen::Menu;
            return;
        };
        let season = &run.save.season_state;
        let played = season.current_match_day;
        let average = season.average_rating();

        if played > 0 && average < self.config.minimum_rating_threshold {
            self.finish_season(SeasonEndKind::Fired, average);
            return;
        }
        if played >= self.config.matches_per_season {
            let kind = if season.team_points >= self.config.promotion_point_target {
                SeasonEndKind::Promoted
            } else {
                SeasonEndKind::Missed
            };
            self.finish_season(kind, average);
            return;
        }

        self.match_rt = None;
        self.result = None;
        self.full_time = None;
        self.training_message = None;
        self.screen = Screen::Hub;
    }

    fn finish_season(&mut self, kind: SeasonEndKind, average: f32) {
        let season = self
            .run
            .as_ref()
            .map(|r| r.save.season_state.clone())
            .unwrap_or_default();

        if kind == SeasonEndKind::Promoted {
            // A conquista de promoção e o contador de temporadas vêm do jogo.
            let _ = self.meta.evaluate_promotion(&self.catalog);
        }
        self.save_meta();
        storage::remove(STORAGE_RUN);

        let (title, body) = match kind {
            SeasonEndKind::Promoted => (
                "🏆 PROMOTED TO DIVISION 3",
                "Your performances dragged the squad over the line. Division 3 football next season — and the bonus creation points are yours to keep.",
            ),
            SeasonEndKind::Fired => (
                "💀 CONTRACT TERMINATED",
                "Your average match rating fell below the board's minimum of 5.0. The club has terminated your contract mid-campaign.",
            ),
            SeasonEndKind::Missed => (
                "❌ PROMOTION MISSED",
                "The campaign is over and the club fell short of the promotion places. The board keeps you on, but the run ends here.",
            ),
        };

        self.season_end = Some(SeasonEndSummary {
            kind,
            title: title.to_string(),
            body: body.to_string(),
            stats: vec![
                (
                    "POINTS".to_string(),
                    format!("{} / {}", season.team_points, self.config.promotion_point_target),
                ),
                (
                    "RECORD".to_string(),
                    format!(
                        "{}W {}D {}L",
                        season.team_wins, season.team_draws, season.team_losses
                    ),
                ),
                ("AVG RATING".to_string(), format!("{:.1}", average)),
                (
                    "MATCHES".to_string(),
                    format!(
                        "{} / {}",
                        season.current_match_day, self.config.matches_per_season
                    ),
                ),
            ],
        });

        self.run = None;
        self.match_rt = None;
        self.result = None;
        self.full_time = None;
        self.screen = Screen::SeasonEnd;
    }

    // -- treino ---------------------------------------------------------------

    /// Gasta XP num ponto de atributo ou skill. A validação, o custo e a
    /// mensagem são os mesmos do centro de treinamento no terminal.
    pub fn train(&mut self, target: UpgradeTarget) {
        let Some(run) = &mut self.run else {
            return;
        };
        let outcome = try_upgrade_stat(
            target,
            &mut run.save.experience,
            &mut run.save.attributes,
            &mut run.save.skills,
            &self.config,
        );
        self.training_message = Some((outcome.success, outcome.message));
        if outcome.success {
            self.save_run();
        }
    }

    // -- partida --------------------------------------------------------------

    fn line(&mut self, minute: String, text: String, kind: FeedKind) -> FeedLine {
        self.feed_key += 1;
        FeedLine {
            key: self.feed_key,
            minute,
            text,
            kind,
        }
    }

    fn push_line(&mut self, minute: String, text: String, kind: FeedKind) {
        let line = self.line(minute, text, kind);
        if let Some(rt) = &mut self.match_rt {
            rt.feed.push(line);
            if rt.feed.len() > FEED_LIMIT {
                let excess = rt.feed.len() - FEED_LIMIT;
                rt.feed.drain(0..excess);
            }
        }
    }

    pub fn kickoff(&mut self) {
        let Some(run) = &self.run else {
            return;
        };
        let match_number = run.save.season_state.current_match_day + 1;
        let total = self.config.matches_per_season;

        let mut state = MatchState::default();
        state.reset(self.config.base_match_rating);

        let mut rng = rand::thread_rng();
        let triggers = football_roguelike::match_director::generate_trigger_minutes(
            &mut rng,
            self.config.max_match_events,
            self.config.match_duration_minutes,
        );

        self.match_rt = Some(MatchRuntime {
            state,
            triggers,
            opportunity: None,
            feed: Vec::new(),
            chain: 0,
        });
        self.result = None;
        self.full_time = None;
        self.screen = Screen::Match;
        self.push_line(
            "00'".to_string(),
            format!("KICKOFF — match {match_number} of {total} is underway."),
            FeedKind::Event,
        );
    }

    /// O relógio só corre quando não há decisão nem resultado na tela.
    pub fn clock_running(&self) -> bool {
        matches!(&self.match_rt, Some(rt) if rt.state.is_active && rt.opportunity.is_none())
            && self.result.is_none()
            && self.screen == Screen::Match
    }

    pub fn tick_millis(&self) -> u64 {
        self.settings.speed.tick_duration().as_millis() as u64
    }

    /// Avança um minuto: comentário de fundo, oportunidade no minuto-gatilho ou
    /// apito final aos 90.
    pub fn tick(&mut self) {
        if !self.clock_running() {
            return;
        }
        let Some(rt) = &mut self.match_rt else {
            return;
        };

        rt.state.current_minute = rt.state.current_minute.saturating_add(1);
        let minute = rt.state.current_minute;
        let is_trigger = rt.triggers.contains(&minute);
        if is_trigger {
            rt.triggers.retain(|m| *m != minute);
        }

        let mut rng = rand::thread_rng();
        let commentary = BACKGROUND_COMMENTARY
            .choose(&mut rng)
            .copied()
            .unwrap_or("The match carries on with intense tactical battles.");
        self.push_line(
            format!("{minute:02}'"),
            commentary.to_string(),
            FeedKind::Clock,
        );

        if is_trigger {
            self.present_opportunity();
            return;
        }
        if minute >= self.config.match_duration_minutes {
            self.close_match();
        }
    }

    fn present_opportunity(&mut self) {
        let Some(run) = &self.run else { return };
        let position = run.save.position;
        let skills = run.save.skills;

        let mut rng = rand::thread_rng();
        let Some(selected) = pick_scenario(&mut rng, &self.scenarios, position, &skills) else {
            return;
        };
        let mut opportunity = selected.clone();
        opportunity.is_chain_step = false;
        simulate_precursor_leadup(&mut rng, &mut opportunity);

        if let Some(rt) = &mut self.match_rt {
            rt.opportunity = Some(opportunity);
        }
    }

    /// Resolve a n-ésima ação da oportunidade na tela.
    pub fn choose(&mut self, index: usize) {
        let (Some(rt), Some(run)) = (&self.match_rt, &self.run) else {
            return;
        };
        let Some(opportunity) = rt.opportunity.clone() else {
            return;
        };
        let Some(action) = opportunity.actions.get(index).cloned() else {
            return;
        };
        if self.result.is_some() {
            return;
        }

        let attrs = run.save.attributes;
        let skills = run.save.skills;
        let math = self.math_for(&action);
        let minute = rt.state.current_minute;

        // Rolagem: o pool do jogador usa o TN da ação, o do adversário o padrão.
        let mut rng = rand::thread_rng();
        let (player_successes, player_rolls) = roll_dice_pool(
            &mut rng,
            math.player_pool,
            self.config.wod_dice_faces,
            math.target_number,
        );
        let (npc_successes, npc_rolls) = roll_dice_pool(
            &mut rng,
            math.npc_pool,
            self.config.wod_dice_faces,
            self.config.wod_target_number,
        );
        let net = player_successes as i32 - npc_successes as i32;

        let rt = self.match_rt.as_mut().unwrap();
        let old_rating = rt.state.player_match_rating;
        let updated = apply_resolution_to_match(
            &mut rt.state,
            net,
            action.outcome_tier_shift,
            &self.config,
        );
        rt.opportunity = None;

        let tier = updated.outcome_tier;
        let next_step = if tier.is_success() {
            match tier {
                OutcomeTier::CriticalSuccess => action
                    .critical_next_step
                    .clone()
                    .or_else(|| action.next_step.clone()),
                _ => action.next_step.clone(),
            }
        } else {
            None
        };

        let goal = if updated.goal_scored_player {
            1
        } else if updated.goal_scored_opponent {
            -1
        } else {
            0
        };

        let message = if tier.is_success() {
            action.get_success_message(tier).to_string()
        } else {
            action.get_fail_message(tier).to_string()
        };

        self.result = Some(Resolution {
            tier,
            message,
            goal,
            old_rating,
            rating: updated.new_rating,
            us: updated.player_team_score,
            them: updated.opponent_team_score,
            minute,
            next_step: next_step.map(|b| *b),
            player_rolls,
            npc_rolls,
            player_successes,
            npc_successes,
            net,
            effective_net: net + action.outcome_tier_shift as i32,
            tier_shift: action.outcome_tier_shift,
            math: ActionMath {
                attr_val: attrs.get(action.attribute),
                skill_val: skills.get(action.skill),
                ..math
            },
            action_text: action.text.clone(),
            attribute: action.attribute,
            skill: action.skill,
        });
    }

    /// Fecha o cartão de resultado: encadeia o passo 2, encerra a partida ou
    /// devolve o relógio.
    pub fn advance(&mut self) {
        let Some(result) = self.result.take() else {
            return;
        };
        if self.match_rt.is_none() {
            return;
        }

        let kind = match result.tier {
            OutcomeTier::CriticalSuccess | OutcomeTier::SolidSuccess => FeedKind::Good,
            OutcomeTier::MinorSuccess | OutcomeTier::MinorFailure => FeedKind::Event,
            OutcomeTier::SolidFailure | OutcomeTier::CriticalFailure => FeedKind::Bad,
        };
        let minute = format!("{:02}'", result.minute);
        self.push_line(
            minute.clone(),
            format!("{} — {}", result.tier.display_name(), result.message),
            kind,
        );
        if result.goal == 1 {
            self.push_line(
                minute.clone(),
                format!(
                    "GOAL! Your team leads the move — {}–{}.",
                    result.us, result.them
                ),
                FeedKind::Goal,
            );
        } else if result.goal == -1 {
            self.push_line(
                minute,
                format!("CONCEDED! Opponent scores — {}–{}.", result.us, result.them),
                FeedKind::Bad,
            );
        }

        if let Some(mut step) = result.next_step {
            let chain = {
                let rt = self.match_rt.as_mut().unwrap();
                rt.chain = rt.chain.saturating_add(1);
                rt.chain
            };
            step.is_chain_step = true;
            step.chain_step_index = chain;
            let mut rng = rand::thread_rng();
            simulate_precursor_leadup(&mut rng, &mut step);
            self.match_rt.as_mut().unwrap().opportunity = Some(step);
            return;
        }

        let rt = self.match_rt.as_mut().unwrap();
        rt.chain = 0;
        if rt.state.current_minute >= self.config.match_duration_minutes {
            self.close_match();
        }
    }

    fn close_match(&mut self) {
        if self.run.is_none() {
            return;
        }
        let Some(rt) = &mut self.match_rt else {
            return;
        };
        rt.state.is_active = false;
        let us = rt.state.player_team_score;
        let them = rt.state.opponent_team_score;
        let raw_rating = rt.state.player_match_rating;

        self.push_line("90'".to_string(), "FULL TIME.".to_string(), FeedKind::Event);

        let run = self.run.as_mut().unwrap();
        let xp = match_xp_reward(&self.config, raw_rating);
        run.save.experience.add_xp(xp);

        let outcome = run
            .save
            .season_state
            .record_match(us, them, raw_rating, &self.config);
        let letter = match outcome.points_awarded {
            3 => 'W',
            1 => 'D',
            _ => 'L',
        };
        run.results.push(MatchResult {
            letter,
            rating: raw_rating,
            us,
            them,
        });

        let unlocks = self
            .meta
            .evaluate_match(us, them, raw_rating, &self.catalog);

        self.save_meta();
        self.save_run();

        let headline = match letter {
            'W' => "🏆 VICTORY — all three points secured.",
            'D' => "⚖ DRAW — a point shared.",
            _ => "❌ DEFEAT — nothing to show for it.",
        };

        self.full_time = Some(FullTimeSummary {
            us,
            them,
            letter,
            rating: raw_rating,
            xp,
            points: outcome.points_awarded,
            headline: headline.to_string(),
            unlocks,
        });
        self.result = None;
        self.screen = Screen::FullTime;
    }

    // -- configurações ---------------------------------------------------------

    pub fn cycle_speed(&mut self) {
        let all = GameSpeed::all();
        let index = all
            .iter()
            .position(|s| *s == self.settings.speed)
            .unwrap_or(0);
        self.settings.speed = all[(index + 1) % all.len()];
        self.config.game_speed = self.settings.speed;
        self.save_settings();
    }

    pub fn cycle_dice(&mut self) {
        self.settings.dice = self.settings.dice.next();
        self.config.show_dice_modifiers = self.settings.dice.shows_pools();
        self.save_settings();
    }

    pub fn reset_career(&mut self) {
        storage::remove(STORAGE_RUN);
        storage::remove(STORAGE_META);
        self.meta = MetaProfile::default();
        self.run = None;
        self.draft = None;
        self.match_rt = None;
        self.result = None;
        self.full_time = None;
        self.season_end = None;
        self.confirm_reset = false;
        self.screen = Screen::Menu;
    }

    // -- navegação -------------------------------------------------------------

    pub fn go_menu(&mut self) {
        self.confirm_reset = false;
        self.screen = Screen::Menu;
    }

    pub fn new_run(&mut self) {
        self.new_draft();
        self.screen = Screen::Position;
    }

    pub fn pick_position(&mut self, position: PlayerPosition) {
        self.set_draft_position(position);
        self.screen = Screen::Draft;
    }

    pub fn back_to_positions(&mut self) {
        self.screen = Screen::Position;
    }

    pub fn start_run(&mut self) {
        if self.finalize_draft() {
            self.enter_hub();
        }
    }

    pub fn open_training(&mut self) {
        self.training_message = None;
        self.screen = Screen::Training;
    }

    pub fn open_trophy(&mut self, from: Screen) {
        self.overlay_back = from;
        self.screen = Screen::Trophy;
    }

    pub fn open_settings(&mut self, from: Screen) {
        self.overlay_back = from;
        self.confirm_reset = false;
        self.screen = Screen::Settings;
    }

    /// Sai de troféus/configurações de volta para onde a tela foi aberta.
    pub fn leave_overlay(&mut self) {
        self.confirm_reset = false;
        if self.overlay_back == Screen::Hub {
            self.enter_hub();
        } else {
            self.screen = Screen::Menu;
        }
    }

    /// Duplo clique para apagar tudo: o primeiro só arma a confirmação.
    pub fn toggle_reset(&mut self) {
        if self.confirm_reset {
            self.reset_career();
        } else {
            self.confirm_reset = true;
        }
    }

    // -- teclado ---------------------------------------------------------------

    /// Ações visíveis da oportunidade na tela, já filtradas por percepção.
    /// O índice devolvido é o da ação dentro do cenário, não o da lista.
    pub fn visible_actions(&self) -> Vec<(usize, OpportunityAction)> {
        let perception = self.perception();
        self.match_rt
            .as_ref()
            .and_then(|rt| rt.opportunity.as_ref())
            .map(|opp| {
                opp.actions
                    .iter()
                    .enumerate()
                    .filter(|(_, action)| action.is_unlocked(perception))
                    .map(|(index, action)| (index, action.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Ações escondidas por percepção insuficiente, para mostrar o cadeado.
    pub fn locked_actions(&self) -> Vec<OpportunityAction> {
        let perception = self.perception();
        self.match_rt
            .as_ref()
            .and_then(|rt| rt.opportunity.as_ref())
            .map(|opp| {
                opp.actions
                    .iter()
                    .filter(|action| !action.is_unlocked(perception))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Quantas entradas numeradas a tela atual oferece ao teclado.
    pub fn menu_len(&self) -> usize {
        match self.screen {
            Screen::Menu => {
                if self.has_save() {
                    4
                } else {
                    3
                }
            }
            Screen::Position => PlayerPosition::all().len(),
            Screen::Hub => 5,
            Screen::Match => self.visible_actions().len(),
            Screen::Settings => 3,
            _ => 0,
        }
    }

    /// Despacha uma tecla de atalho a partir da tela ativa.
    pub fn hotkey(&mut self, key: crate::hotkeys::Hotkey) {
        use crate::hotkeys::Hotkey;

        match key {
            Hotkey::Enter => self.hotkey_enter(),
            Hotkey::Number(index) => {
                if index >= self.menu_len() {
                    return;
                }
                self.hotkey_number(index);
            }
        }
    }

    fn hotkey_enter(&mut self) {
        match self.screen {
            Screen::Menu => self.hotkey_number(0),
            Screen::Draft => self.start_run(),
            Screen::Hub => self.play(),
            Screen::Training | Screen::Trophy | Screen::Settings => self.leave_overlay_or_hub(),
            Screen::Match => {
                if self.result.is_some() {
                    self.advance();
                }
            }
            Screen::FullTime => self.enter_hub(),
            Screen::SeasonEnd => self.new_run(),
            Screen::Position => {}
        }
    }

    fn leave_overlay_or_hub(&mut self) {
        if self.screen == Screen::Training {
            self.enter_hub();
        } else {
            self.leave_overlay();
        }
    }

    fn hotkey_number(&mut self, index: usize) {
        match self.screen {
            Screen::Menu => {
                // "Continue campaign" só existe quando há save.
                let offset = if self.has_save() { 0 } else { 1 };
                match index + offset {
                    0 => self.enter_hub(),
                    1 => self.new_run(),
                    2 => self.open_trophy(Screen::Menu),
                    _ => self.open_settings(Screen::Menu),
                }
            }
            Screen::Position => {
                if let Some(position) = PlayerPosition::all().get(index) {
                    self.pick_position(*position);
                }
            }
            Screen::Hub => match index {
                0 => self.play(),
                1 => self.open_training(),
                2 => self.open_trophy(Screen::Hub),
                3 => self.open_settings(Screen::Hub),
                _ => self.go_menu(),
            },
            Screen::Match => {
                if self.result.is_none() {
                    if let Some((action_index, _)) = self.visible_actions().get(index) {
                        self.choose(*action_index);
                    }
                }
            }
            Screen::Settings => match index {
                0 => self.cycle_speed(),
                1 => self.cycle_dice(),
                _ => self.toggle_reset(),
            },
            _ => {}
        }
    }

    pub fn play(&mut self) {
        self.kickoff();
    }
}

// ------------------------------------------------------------------ apresentação

/// "Striker (ST)" -> ("Striker", "ST"), a partir do nome que o jogo já define.
pub fn position_parts(position: PlayerPosition) -> (String, String) {
    let full = position.display_name();
    match full.split_once(" (") {
        Some((name, rest)) => (name.to_string(), rest.trim_end_matches(')').to_string()),
        None => (full.to_string(), full.to_string()),
    }
}

/// Cor do tier no cartão de resultado e no feed.
pub fn tier_tone(tier: OutcomeTier) -> &'static str {
    match tier {
        OutcomeTier::CriticalSuccess | OutcomeTier::SolidSuccess => "var(--green)",
        OutcomeTier::MinorSuccess | OutcomeTier::MinorFailure => "var(--amber)",
        OutcomeTier::SolidFailure | OutcomeTier::CriticalFailure => "var(--danger)",
    }
}

/// Bolinhas cheias/vazias de um stat, no formato do handoff.
pub fn dots(value: u8, max: u8) -> (String, String) {
    let filled = value.min(max) as usize;
    ("●".repeat(filled), "○".repeat(max as usize - filled))
}
