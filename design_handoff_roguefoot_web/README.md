# Handoff: rogueFoot — frontend web jogável

## Overview
O rogueFoot hoje é um jogo de texto que roda no terminal (Rust + Bevy ECS headless, entrada por `stdin`).
Este pacote entrega o **frontend web jogável**: menu inicial, criação de personagem com distribuição de
pontos, hub da liga, treino, e a narração do jogo minuto a minuto com as escolhas táticas resolvidas
por dados d10 — só texto e botões, como foi pedido.

O protótipo é **funcional de ponta a ponta**: dá pra começar uma run, jogar as 5 partidas da temporada,
subir de divisão, ser demitido, ganhar XP, treinar atributos e desbloquear achievements. Ele salva em
`localStorage` (equivalente a `savegame.json` + `meta_profile.json`).

## About the Design Files
Os arquivos deste bundle são **referência de design + porte de referência das regras**, não código de
produção pra colar no repo. O `rogueFoot.dc.html` roda num runtime próprio de prototipagem (Design
Components), então **não** copie o arquivo pro projeto como está.

O que se aproveita direto:
- **`scenarios.js`** — dados de cenário extraídos do `match_director.rs`, prontos pro browser. Gerado
  por script, então é descartável/regenerável (ver *Sync workflow*).
- **A classe de lógica dentro do `rogueFoot.dc.html`** — o motor (pools de dados, tiers, momentum,
  chains, percepção, temporada, XP, achievements) em JS puro. É a peça a ser extraída para um
  `engine.js` sem React e depois consumida pela view.
- **Os tokens e o layout** descritos abaixo — pra recriar a tela pixel a pixel.

## Fidelity
**Hi-fi.** Cores, tipografia, espaçamento, estados de hover e as interações estão finais no protótipo.
Recrie a UI fielmente; se o projeto ganhar um design system depois, os tokens abaixo são o ponto de partida.

---

## Decisão de arquitetura (escolha uma antes de codar)

### Opção A — Web standalone (rápido, é o que o protótipo já faz)
As regras rodam em JS no browser; o Rust segue sendo a versão terminal.
- **Prós:** deploy é um `index.html` estático; zero toolchain nova; já está pronto e testado.
- **Contra:** duas implementações das mesmas regras. Toda mudança de fórmula tem que ser feita nos dois lados.
- **Mitigação obrigatória:** os *dados* (cenários, ações, lead-ups, comentários) nunca são duplicados à
  mão — saem do `.rs` pelo script (ver *Sync workflow*). Só as ~150 linhas de fórmula ficam duplicadas.

### Opção B — Rust via WebAssembly (recomendado se isso vai ser mantido)
O motor real vira a fonte única da verdade e o HTML é só a view.
1. `Cargo.toml`: adicionar `[lib] crate-type = ["cdylib", "rlib"]` e `wasm-bindgen`.
2. Extrair o loop de jogo do `io_game_loop.rs` (que hoje mistura regra com `println!`/`stdin`) para uma
   API sem I/O, exposta com `#[wasm_bindgen]`:
   ```rust
   #[wasm_bindgen] impl Game {
     pub fn new(seed: u64) -> Game;
     pub fn start_run(&mut self, position: &str, attrs: JsValue, skills: JsValue);
     pub fn tick(&mut self) -> JsValue;          // { minute, commentary, opportunity? , full_time? }
     pub fn choose(&mut self, action_index: usize) -> JsValue; // { tier, msg, rolls, rating, score, next_step? }
     pub fn snapshot(&self) -> JsValue;          // save/load
   }
   ```
   Bevy headless não é necessário no wasm: a resolução (`resolution.rs`), o tradutor
   (`outcome_translator.rs`) e o diretor (`match_director.rs`) já são quase funções puras — o valor está
   nelas, não no ECS. Vale extrair as regras para funções puras e deixar os `System`s do Bevy como
   invólucro fino da versão terminal.
3. Build com `wasm-pack build --target web` e trocar, na view, as funções do `engine.js` pelas chamadas
   do wasm. Os eventos que a view precisa são exatamente os que o protótipo já consome (ver *State*).

Ordem sugerida: entregar A (a view fica pronta e jogável), depois migrar o núcleo pra B mantendo a mesma
interface de eventos — a view não muda.

---

## Sync workflow (obrigatório em qualquer opção)
`tools/extract_scenarios.mjs` parseia os literais Rust de `build_default_scenarios()` e o
`BACKGROUND_COMMENTARY`, e escreve `scenarios.js`:

```bash
node tools/extract_scenarios.mjs src/match_director.rs web/src/scenarios.js
# ok → web/src/scenarios.js
#   12 cenários · 61 ações · 5 passos encadeados · 12 linhas de comentário
```

Coloque isso num `npm run gen:scenarios` (ou num `build.rs`/Makefile) e rode no CI. Nunca edite
`scenarios.js` à mão. O parser entende: struct literals, `vec![]`, `Some`/`None`, `Box::new`,
`PrecursorLeadup::new(..)`, `"...".to_string()`, enums (`SkillType::Passing` → `"Passing"`), números
negativos e comentários `//`.

---

## Regras: mapa Rust → JS
Tudo abaixo está implementado no protótipo e confere com os testes do repo.

| Regra | Rust | Implementação no protótipo |
|---|---|---|
| Pool do jogador | `OpportunityAction::calculate_player_dice_pool` | `max(1, attr + skill + player_dice_modifier + momentum)` |
| Pool do adversário | `match_clock_system` / ação | `max(1, baseline_npc_pool + npc_pool_modifier)` |
| Target number | `calculate_player_target_number` | `clamp(8 + tn_modifier + (skill === 0 ? 1 : 0), 2, 10)`; NPC sempre 8+ |
| Sucessos | `roll_dice_pool` | d10 por dado, conta `>= TN` |
| Net / tiers | `OutcomeTier::from_net_successes_with_shift` | `eff = (ps - ns) + outcome_tier_shift`; `>=3 CS`, `2 SS`, `1 MS`, `<=-3 CF`, `<=-2 SF`, resto `MF` |
| Rating | `OutcomeTier::rating_impact` | ±1.5 / ±1.0 / ±0.5, `clamp(1, 10)`, base 6.0 |
| Gols | `outcome_translator_system` | `eff >= 2` gol seu, `eff <= -2` gol sofrido |
| Momentum | `momentum_bonus` | CS `+1` dado, CF `−1` dado, aplicado na ação seguinte |
| Percepção | `is_unlocked` | `vision + positioning >= min_perception` libera a ação oculta |
| Lead-up | `simulate_precursor_leadup` | sorteia 1 lead-up e soma os deltas na ação correspondente |
| Chains | `next_step` / `critical_next_step` | CS usa `critical_next_step ?? next_step`; SS/MS usam `next_step` |
| Relógio | `match_clock_system` | 90 minutos, 5 minutos-gatilho sorteados em `1..89`, comentário por minuto |
| Custo de criação | `point_cost_for_next_rank` | N-ésimo ponto custa N (attr base 1, skill base 0, cap 5), pool 12 + bônus |
| XP da partida | `full_time_system` | `50 + round(rating × 10)` |
| Custo de treino | `xp_cost_for_stat` | attr `200 × (val+1)`, skill `100 × (val+1)` |
| Temporada | `season.rs` | 3/1/0 pontos, 5 partidas, promoção com `>= 10` pts |
| Demissão | `league_hub_display_system` | média de rating `< 5.0` com pelo menos 1 partida jogada |
| Achievements | `achievements.rs` | `first_win`, `clean_sheet` (secreto), `masterclass` (rating ≥ 9), `div3_promotion` (+3) |

**Atenção (bug de UX herdado do terminal):** no Rust, `season_conclusion_system` encerra o processo
(`AppExit`) ao fim da temporada. No web isso virou tela de conclusão com "New campaign" / "Main menu".

---

## Screens / Views

Todas as telas: largura máx. `1060px`, centralizadas, `padding: clamp(14px, 2.6vw/3vw, 32px)`.
Header fixo em todas (`rogueFoot` 19px/700 + `DIVISION 4 · ROAD TO PROMOTION` 10.5px/letter-spacing .16em
+ linha de carreira à direita, 11px), borda inferior `1px solid oklch(0.28 0.013 150)`, `margin-bottom: 22px`.

### 1. Main menu
- **Purpose:** continuar run salva, começar nova, trophy room, settings.
- **Layout:** coluna única, `max-width: 620px`, `gap: 20px`.
- **Componentes:** intro 12.5px `line-height 1.7` cor dim + cursor `▌` piscando (`@keyframes` 1.1s
  `steps(1)`, opacidade 1 → 0.12); card "SAVED RUN FOUND" (borda verde `oklch(0.40 0.06 148)`, fundo
  `oklch(0.20 0.016 150)`, label 10.5px/.14em verde + linha 13px com posição, `match n/5`, pontos, média);
  botões de menu (ver *Botão de lista*); rodapé 11px "Number keys work everywhere · Enter confirms".
- **Copy:** "Create a footballer, survive five fixtures, hit 10 points and win promotion. / Contested d10
  pools decide every choice."

### 2. Character creation · position
- 5 cards clicáveis: badge `[n]`, sigla (ST/WG/MF/DF/GK) 13px/700 verde numa coluna de 30px, nome 14px/600,
  descrição 11.5px dim — textos vindos de `PlayerPosition::description()`.
- Link "← back to main menu" (12px, borda inferior 1px).

### 3. Character creation · stats
- Cabeçalho: "Attributes & skills" 15px/700 + posição 12px dim + "X / Y points left" 13px/600 âmbar (direita).
- Nota 11.5px dim: "Diminishing returns: the Nth point in a stat costs N. Untrained skills (0) roll at +1 difficulty."
- Duas seções ("ATTRIBUTES · BASE 1", "SKILLS · BASE 0", label 10.5px/.14em dim). Cada linha: nome 13px
  (largura 96px), dots `●●●○○` (`letter-spacing: 2px`, 14px; cheios verde `oklch(0.78 0.15 148)`, vazios
  `oklch(0.34 0.012 150)`), custo 11.5px dim (`+1 = N pts` / `MAX`), botões `−` e `+` 30×28px.
  Borda inferior por linha `1px solid oklch(0.235 0.012 150)`, `padding: 8px 0`.
- Botão `+`/`−` desabilitado: borda `oklch(0.26 0.012 150)`, texto `oklch(0.36 0.012 150)`, cursor default.
- Rodapé: CTA primário "SIGN CONTRACT & START →" (fundo verde, texto `oklch(0.17 0.02 150)`, 13.5px/700,
  `padding: 12px 20px`), "reset points" (outline), "← change position" (texto).

### 4. League hub
- **Layout:** duas colunas `flex-wrap` — esquerda `flex: 1 1 380px` (título + botões), direita `flex: 1 1 260px`
  (cards). Abaixo de ~660px empilha.
- **Esquerda:** "League hub · match N of 5" 15px/700 + subtítulo 12px dim; 5 botões de lista
  (Play match N / Training ground / Trophy room / Settings / Save & return to main menu) com subtítulo dinâmico.
- **Direita, card CAMPAIGN:** grid 2×2 (POINTS `n / 10` verde, RECORD `nW nD nL`, AVG RATING — vermelho
  `oklch(0.66 0.18 25)` quando a média fica abaixo de 5.6, XP âmbar), valores 16px/600 `tabular-nums`,
  labels 10px/.1em dim. Abaixo, 5 *pips* de 26×26px do calendário: `·` vazio, `W` verde, `D` âmbar, `L` vermelho.
- **Direita, card SQUAD SHEET:** 9 linhas nome (88px, 11.5px) + dots 13px.
- Cards: fundo `oklch(0.185 0.011 152)`, borda `1px solid oklch(0.28 0.013 150)`, `padding: 14px`.

### 5. Training ground
- Igual à tela de stats, mas cada linha termina num botão de custo (`+1 · 400 XP`), habilitado só com XP
  suficiente (borda `oklch(0.52 0.08 148)` / texto `oklch(0.86 0.10 148)`; desabilitado cinza).
- Linha de feedback 12px (`✅ Passing raised to 3 for 300 XP.` / `Not enough XP — …`).

### 6. Match (tela principal)
- **Layout:** duas colunas — esquerda `flex: 1 1 440px` (scoreboard + card ativo), direita `flex: 1 1 270px`
  (LIVE FEED). Empilha no mobile com o card de decisão primeiro.
- **Scoreboard:** minuto 21px/700 âmbar `tabular-nums` (`04'`), placar 21px/700 (`1 – 1`), RATING e MOMENTUM
  (label 9.5px/.12em dim + valor 14px/600; momentum `+1 die` verde / `−1 die` vermelho / `level` dim) e, à
  direita, botão `SPEED · Normal` 10.5px/.1em que cicla Slow → Normal → Fast → Instant.
- **Card de oportunidade:** borda `1px solid oklch(0.44 0.07 80)`, fundo `oklch(0.195 0.013 130)`,
  `padding: 16px`, `animation: rfIn 180ms ease-out` (fade + `translateY(4px)`).
  - Badge âmbar sólido `MINUTE 12 · OPPORTUNITY` ou `CHAINED SEQUENCE · STEP 2` (10px/.14em/700, texto escuro).
  - Título 15px/700 (`Opportunity.title`).
  - Lead-up: `⚡ MATCH LEAD-UP · <título>` 11.5px âmbar + narrativa 13px `line-height 1.6`. Sem lead-up,
    cai pro `context_preamble`; sem ele, pra linha de momentum do tier anterior (as 6 strings de
    `formatted_description`).
  - Descrição 14px `line-height 1.6` `text-wrap: pretty`.
  - "CHOOSE YOUR ACTION" 10px/.14em dim, depois os botões de ação: badge `[n]`, texto 13.5px/600 (âmbar
    quando a ação tem `tactical_tag`, ex. `🌟 [TACTICAL VISION - …]`), meta 11px dim
    `Vision 2 + Passing 3 · 3d vs 3d · TN 9+`.
  - Ações bloqueadas: caixa `1px dashed`, 11.5px dim, `🔒 Hidden tactical action — requires Vision +
    Positioning ≥ 7 (you have 5)`.
- **Card de resolução:** borda/badge/texto na cor do tier (bom `oklch(0.78 0.15 148)`, neutro
  `oklch(0.80 0.15 78)`, ruim `oklch(0.70 0.17 25)`); badge com o nome do tier, mensagem 14px/600 na cor do
  tier; bloco de dados com chips 24×24px por dado (acerto: borda/fundo/texto na cor do lado — seu verde,
  adversário vermelho; erro: cinza), linhas `3 successes · 6d at TN 7+`, `Net +3 · tier shift +1 → effective
  +4 → CRITICAL SUCCESS`; rodapé com `Rating 5.0 → 6.5 (+1.5)`, `Score 1 – 1` e o CTA `RESUME MATCH →` /
  `NEXT PHASE →` (quando existe chain).
- **LIVE FEED:** header `LIVE FEED` 10px/.14em; lista `height: min(56vh, 520px)`, `overflow-y: auto`,
  auto-scroll pro fim (`scrollTop = scrollHeight`, nunca `scrollIntoView`), `gap: 6px`; cada linha = minuto
  30px `tabular-nums` dim + texto. Cores por tipo: comentário `oklch(0.52 0.012 145)`, evento
  `oklch(0.88 0.01 140)`, sucesso verde, falha vermelho, gol âmbar/700. Mantém as últimas 70 linhas.
- **Estado de espera:** caixa `1px dashed` 12.5px dim "The match is flowing. Next decision incoming…".

### 7. Full time
- Card verde: label `FULL TIME`, placar 34px/700, resultado 14px/600 (`🏆 VICTORY — all three points
  secured.` / `⚖ DRAW — a point shared.` / `❌ DEFEAT — nothing to show for it.`), e três métricas
  (MATCH RATING, XP EARNED âmbar, LEAGUE POINTS).
- Card âmbar por achievement desbloqueado: `🏆 ACHIEVEMENT UNLOCKED · <nome>` + descrição.
- CTA `CONTINUE →`.

### 8. Season conclusion
- Card na cor do desfecho: título 19px/700 (`🏆 PROMOTED TO DIVISION 3` verde / `💀 CONTRACT TERMINATED`
  vermelho / `❌ PROMOTION MISSED` âmbar), corpo 13.5px, 4 métricas (POINTS `n / 10`, RECORD, AVG RATING, MATCHES).
- Botões: `NEW CAMPAIGN` (primário) e `main menu` (outline).

### 9. Trophy room
- Título + `n / 4 unlocked · +N bonus creation points` âmbar; linha de carreira 11.5px dim.
- Um card por achievement: tag `UNLOCKED` (verde) / `LOCKED` (cinza) / `SECRET` (roxo
  `oklch(0.45 0.10 320)` / `oklch(0.72 0.13 320)`), nome 13px/600, pontos à direita, descrição 11.5px dim.
  Secreto e não desbloqueado: nome `???` e a descrição de mistério do Rust.

### 10. Settings
- 3 linhas clicáveis (label 13.5px/600 + hint 11px dim + valor 12px/600 âmbar à direita):
  velocidade da simulação (cicla), detalhe dos dados (`off` / `short` / `full`), e reset de carreira com
  dupla confirmação (valor vira `CONFIRM` vermelho).

### Botão de lista (padrão reutilizado em menu / posições / hub / ações / settings)
```
display:flex; align-items:center; gap:13px; width:100%;
background:oklch(0.20 0.011 152); border:1px solid oklch(0.29 0.013 150);
padding:13px 15px; transition:background 120ms, border-color 120ms;
:hover → background:oklch(0.26 0.015 152); border-color:oklch(0.60 0.10 148);
badge [n] → 21×21px, borda oklch(0.38 0.02 150), 11px, cor oklch(0.64 0.012 145)
```

---

## Interactions & Behavior
- **Teclado:** dígitos `1–9` acionam o n-ésimo item da lista visível (menu, posições, hub, ações,
  settings); `Enter` confirma a ação primária da tela (jogar, continuar, resumir). É o que mantém a
  sensação de terminal — não deixe de fora.
- **Relógio:** `setInterval` com duração por velocidade (Slow 1000ms, Normal 500ms, Fast 150ms, Instant
  15ms por minuto). Pausa quando chega num minuto-gatilho e ao fim (90'). **Pause em
  `visibilitychange: hidden` e retome quando visível** — browser trava timer em aba oculta e o relógio
  parece congelar.
- **Resolução:** a escolha rola os dados na hora e mostra o card; o jogo só volta a correr no clique de
  `RESUME MATCH →`. Isso é uma mudança consciente frente ao Rust (que retoma sozinho): dá tempo de ler.
- **Chains:** com `next_step`/`critical_next_step`, o CTA vira `NEXT PHASE →` e a próxima oportunidade
  aparece no mesmo minuto, com badge de step. `chain_depth` volta a 0 quando a sequência acaba.
- **Feed:** cada resolução escreve no feed (tier + mensagem, e a linha de gol quando houve gol), então o
  histórico da partida fica legível até o fim.
- **Animações:** só `rfIn` (fade + 4px, 180ms ease-out) nos cards que entram e o cursor piscando. Nada além.
- **Responsivo:** tudo em `flex-wrap` + `clamp()`; sem media query. Alvos de toque ≥ 44px no mobile —
  revisar os botões `+`/`−` (28px) ao portar pra mobile de verdade.
- **CRT:** overlay opcional de scanlines (`repeating-linear-gradient` 1px/3px, `rgba(255,255,255,.018)`,
  `mix-blend-mode: screen`, `pointer-events: none`).

## State Management
Estado do protótipo (mesmo shape que a API wasm deveria devolver):
- `screen`: `menu | pos | stats | hub | train | match | full | end | trophy | settings`
- `meta` → **persistido** (`roguefoot.meta.v1`): `{ unlocked[], runs, seasonsWon, matchesPlayed }`
- `run` → **persistido** (`roguefoot.run.v1`): `{ position, attributes{4}, skills{5},
  experience{current_xp, career_total_xp}, season{current_match_day, team_points, team_wins, team_draws,
  team_losses, player_ratings_history[], results[]} }` — espelha o `SaveData` do `persistence.rs`;
  `results[]` (`{r:'W'|'D'|'L', rating, us, them}`) é adição do frontend, pros pips do calendário.
- `settings` → **persistido** (`roguefoot.settings.v1`): `{ speed, dice }`
- `draft` (criação): `{ position, attributes, skills, pool, left }`
- `match` (efêmero, não salvo — igual ao Rust): `{ minute, us, them, rating, momentum, lastTier, chain,
  active, triggers[], opp, feed[] }`
- `result` (resolução aberta): tier, mensagem, `pr[]`/`nr[]` (dados rolados), `ps`/`ns`, `net`, `eff`,
  pools, TN, `next`
- Autosave: ao criar personagem, a cada upgrade no treino e no fim de cada partida. A run é apagada na
  conclusão da temporada (promovido, demitido ou alvo perdido) — roguelike.

## Design Tokens
```
bg              oklch(0.155 0.010 152)   /* quase preto, verde levíssimo */
surface         oklch(0.185 0.011 152)   /* cards */
surface-raised  oklch(0.20 0.011 152)    /* botões */
surface-hover   oklch(0.26 0.015 152)
border          oklch(0.28 0.013 150)
border-strong   oklch(0.38 0.02 150)
border-subtle   oklch(0.235 0.012 150)
text            oklch(0.93 0.008 140)
text-dim        oklch(0.62 0.012 145)
text-faint      oklch(0.52 0.012 145)
accent-green    oklch(0.78 0.15 148)     /* sucesso, primário, dots cheios */
accent-amber    oklch(0.80 0.15 78)      /* atenção, XP, oportunidade, gol */
danger          oklch(0.70 0.17 25)      /* falha, demissão */
secret          oklch(0.72 0.13 320)     /* tag de achievement secreto */
dot-empty       oklch(0.34 0.012 150)
on-accent       oklch(0.17 0.02 150)     /* texto sobre botão preenchido */

type    IBM Plex Mono (400/500/600/700), fallback ui-monospace/SFMono-Regular/monospace
escala  9.5 · 10 · 10.5 · 11 · 11.5 · 12 · 12.5 · 13 · 13.5 · 14 · 15 · 16 · 19 · 21 · 34 px
tracking .1em–.16em em labels caixa-alta; -0.01em no logo
radius  0 (nada arredondado — é terminal)
espaço  3 · 6 · 8 · 9 · 10 · 12 · 13 · 14 · 16 · 18 · 20 · 22 px
números font-variant-numeric: tabular-nums em relógio, placar, rating, dados
```

## Assets
Nenhuma imagem. Só a fonte IBM Plex Mono (Google Fonts) e os emoji que já vêm das strings do Rust
(`⚡ 🌟 🏆 💀 ⚖ ❌ 🔒 ⚠️ 🛡️ 🔥 🔄 👟`). Não adicione emoji novo na interface.

## Files
| Arquivo | O que é |
|---|---|
| `rogueFoot.dc.html` | Protótipo jogável (referência visual + motor em JS na classe de lógica) |
| `scenarios.js` | 12 cenários / 61 ações / 5 chains / 25 lead-ups + 12 linhas de comentário, extraídos do Rust |
| `tools/extract_scenarios.mjs` | Gera o `scenarios.js` a partir de `src/match_director.rs` |
| `CLAUDE_CODE_PROMPT.md` | Prompt pronto pra colar no Claude Code |

Fontes no repo Rust: `data_config.rs` (constantes, tiers, custos), `resolution.rs` (d10),
`outcome_translator.rs` (rating/gol/momentum), `match_director.rs` (relógio, cenários, lead-ups),
`character_creation.rs` (draft), `progression.rs` (treino), `season.rs` (temporada),
`achievements.rs` (meta), `persistence.rs` (save), `io_game_loop.rs` (fluxo de telas — é o mapa das telas).
