# Proposta — Opção B: motor Rust no browser via WebAssembly

**Status: proposta. Nada disso está implementado.** Hoje o frontend em `web/`
roda a Opção A do handoff: as regras estão portadas para `web/src/engine.ts` e o
Rust segue sendo a versão terminal. Isso significa **duas implementações das
mesmas ~200 linhas de fórmula**. Esta proposta descreve como transformar o Rust
na fonte única da verdade sem reescrever a interface.

## Por que

- `web/src/engine.ts` e `src/{resolution,outcome_translator,data_config,progression,season,achievements}.rs`
  precisam ser alterados em par. Os testes (`web/src/engine.test.ts` espelhando
  `tests/*.rs`) detectam a divergência, mas só depois que ela acontece.
- Os *dados* já são derivados do Rust (`tools/extract_scenarios.mjs`), então a
  única duplicação que sobra é a das regras — exatamente o que o wasm elimina.
- Custo: o frontend passa a exigir toolchain Rust + `wasm-pack` no build.

## O que muda no Rust

O núcleo já é quase funcional puro — o ECS é invólucro, não regra:

| Já é puro (dá para expor direto) | Precisa ser extraído do Bevy |
| --- | --- |
| `resolution.rs::roll_dice_pool` | `resolution.rs::resolve_action_system` (usa `EventReader`/`thread_rng`) |
| `data_config.rs` (tiers, custos, XP) | `outcome_translator.rs::outcome_translator_system` |
| `match_director.rs::{simulate_precursor_leadup, build_default_scenarios}`, `Opportunity::*`, `OpportunityAction::*` | `match_director.rs::match_clock_system` |
| `season.rs::SeasonState::average_rating` | `season.rs::season_progression_system` |
| `achievements.rs::MetaProfile::*` | `achievements.rs::achievement_evaluation_system` |
| `persistence.rs` (serde já pronto) | `io_game_loop.rs` inteiro (mistura regra com `println!`/`stdin`) |

O trabalho real é o mesmo em todos os casos: mover o corpo do `System` para uma
função livre que recebe estado e devolve o resultado, e deixar o `System` como
três linhas chamando essa função. Os testes existentes em `tests/` continuam
válidos porque continuam exercitando o `App` do Bevy.

### Passos

1. **`Cargo.toml`**

   ```toml
   [lib]
   crate-type = ["cdylib", "rlib"]

   [dependencies]
   wasm-bindgen = "0.2"
   serde-wasm-bindgen = "0.6"
   getrandom = { version = "0.2", features = ["js"] }   # rand no wasm32
   ```

   `cdylib` para o wasm, `rlib` para os testes e o binário do terminal
   continuarem compilando.

2. **Extrair as regras dos systems** (item por item da tabela acima). Nenhuma
   fórmula muda; é só recolocação. Cada extração é um commit isolado que mantém
   `cargo test` verde — dá para parar no meio sem quebrar o terminal.

3. **Núcleo sem I/O: `src/game_core.rs`.** Uma struct `Game` que guarda
   `MetaProfile`, a run (`SaveData`) e o estado efêmero da partida, com um RNG
   semeado (`StdRng::seed_from_u64`) em vez de `thread_rng` — o mesmo seed
   reproduz a mesma partida, o que torna o motor testável de ponta a ponta.

4. **Fachada wasm: `src/wasm_api.rs`.** A interface precisa devolver exatamente
   os eventos que a view já consome hoje (`web/src/types.ts::EngineEvent`):

   ```rust
   #[wasm_bindgen]
   impl Game {
     pub fn new(seed: u64) -> Game;
     pub fn hydrate(&mut self, run: JsValue, meta: JsValue, settings: JsValue);
     pub fn new_draft(&mut self) -> JsValue;                    // DraftState
     pub fn bump(&mut self, kind: &str, key: &str, dir: i32) -> JsValue;
     pub fn finalize_draft(&mut self, position: &str) -> bool;
     pub fn enter_hub(&mut self) -> JsValue;                    // noop | season_end
     pub fn train(&mut self, kind: &str, key: &str) -> JsValue; // training
     pub fn kickoff(&mut self);
     pub fn tick(&mut self) -> JsValue;                         // minute | opportunity | full_time
     pub fn choose(&mut self, action_index: usize) -> JsValue;  // resolution
     pub fn advance(&mut self) -> JsValue;                      // minute | chain | full_time
     pub fn snapshot(&self) -> JsValue;                         // SaveData + MetaProfile
   }
   ```

   Serialização com `serde-wasm-bindgen`. Bevy **não** entra no wasm: o
   `MinimalPlugins` + `ScheduleRunnerPlugin` só existe para o terminal.

5. **Build**

   ```bash
   wasm-pack build --target web --out-dir web/src/wasm
   ```

   Entra em `web/package.json` como `gen:wasm`, e em `prebuild`/`pretest` junto
   com `gen:scenarios`. `web/src/wasm/` vai para o `.gitignore` pelo mesmo
   motivo que `scenarios.js`.

6. **Trocar o motor na view.** `web/src/engine.ts` vira um adaptador fino:
   mesma superfície pública (`GameEngine` com `tick`/`choose`/`advance`/
   `enterHub`/`train`, `subscribe`, `getVersion`), só que cada método delega ao
   wasm e converte o `JsValue` no `EngineEvent` tipado. **Nenhuma tela muda** —
   `App.tsx` e `screens/*` continuam consumindo os mesmos eventos.

   O que some de `engine.ts`: `resolve`, `actionMath`, `tierOf`, `applyLeadup`,
   `pickScenario`, `triggerMinutes`, `costNext`, `xpCost`, `matchXp` e as
   constantes de regra. O que fica: o `StoragePort` (localStorage é do browser),
   o relógio/`setInterval` e o roteamento de telas.

7. **Testes.** `web/src/engine.test.ts` passa a rodar contra o wasm com um seed
   fixo — os mesmos números, agora validando a integração em vez de uma segunda
   implementação. Precisa de `environment: 'node'` com o `.wasm` carregado via
   `vitest` (`--target web` exige `init()`; alternativa é `--target nodejs` num
   segundo build só para teste). Os testes de dados de cenário continuam
   valendo como estão.

## Riscos e pontos de atenção

- **Tamanho do bundle**: o wasm com o banco de cenários embutido deve ficar na
  casa de algumas centenas de KB. Se incomodar, `wasm-opt -Oz` e manter os
  cenários vindo do JS gerado em vez de compilados no wasm.
- **`getrandom` no wasm32** exige a feature `js`; sem ela o build passa e o
  runtime quebra.
- **`u8`/`u16` vs `number`**: os campos do Rust são inteiros pequenos e podem
  saturar (`saturating_add`). O JS hoje não satura. Ao migrar, a saturação passa
  a valer no web também — é o comportamento correto (o Rust ganha), mas muda o
  jogo em casos extremos.
- **Estado efêmero da partida** hoje não é serializado (igual ao terminal). Se
  `snapshot()` passar a incluí-lo, dá para salvar no meio da partida — melhoria
  possível, não obrigatória.

## Ordem sugerida

Passos 2 e 3 primeiro, sozinhos: extrair as regras dos systems tem valor mesmo
que o wasm nunca aconteça (deixa o Rust testável sem subir um `App` do Bevy). Os
passos 4–7 podem vir depois, em uma branch separada, com o `engine.ts` atual
servindo de fallback até o wasm passar nos mesmos testes.
