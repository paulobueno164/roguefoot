# Prompt pro Claude Code

Cole isso na raiz do repo `roguefoot` com a pasta `design_handoff_roguefoot_web/` dentro dele.

---

Você vai adicionar um frontend web jogável ao rogueFoot, que hoje só roda no terminal.

Leia primeiro `design_handoff_roguefoot_web/README.md` por completo — ele tem o mapa das regras
(Rust → JS), as 10 telas com medidas e cores exatas, os tokens de design e as duas opções de
arquitetura. `design_handoff_roguefoot_web/rogueFoot.dc.html` é o protótipo jogável: use como
referência de comportamento e de visual, **não** copie o arquivo pro projeto (ele depende de um runtime
de prototipagem).

Faça nesta ordem:

1. **Sem tocar no Rust ainda**, crie `web/` com Vite + React + TypeScript (ou o que já existir no repo,
   se existir).

2. Copie `tools/extract_scenarios.mjs` pro repo e adicione o script `gen:scenarios`:
   `node tools/extract_scenarios.mjs src/match_director.rs web/src/scenarios.js`.
   Rode e confirme a saída: 12 cenários, 61 ações, 5 passos encadeados, 12 linhas de comentário.
   `web/src/scenarios.js` é gerado — adicione no `.gitignore` ou marque como gerado, e nunca edite à mão.

3. Extraia o motor do protótipo (a classe de lógica dentro do `.dc.html`) para `web/src/engine.ts`, **sem
   React**: funções puras (`rollPool`, `tierOf`, `actionMath`, `applyLeadup`, `pickScenario`,
   `resolve`, `costNext`, `xpCost`) + um `GameEngine` que guarda o estado e devolve eventos. Tipar tudo.
   Confira cada fórmula contra a tabela do README e contra os testes em `tests/` — os números têm que
   bater com `phase2_match_test.rs`, `phase3_season_test.rs` e `phase4_event_complexity_test.rs`.

4. Escreva testes do motor (vitest) espelhando os testes Rust: tiers por net successes, clamp de rating
   1–10, gol em `eff >= 2` / `eff <= -2`, momentum ±1, custo do N-ésimo ponto = N, XP `50 + rating×10`,
   custo de treino `200×lvl` / `100×lvl`, promoção com ≥10 pts, demissão com média <5.0.

5. Só então construa a UI, tela por tela, seguindo o README (tokens, tamanhos, estados de hover,
   atalhos de teclado 1–9 e Enter, pausa do relógio em `visibilitychange`, auto-scroll do feed sem
   `scrollIntoView`). Persistência em `localStorage` nas chaves `roguefoot.run.v1`,
   `roguefoot.meta.v1`, `roguefoot.settings.v1`, com o mesmo shape do `SaveData` do `persistence.rs`.

6. Ao final: `npm run build` limpo, `cargo test` ainda passando (nada no Rust deve ter mudado), e um
   `web/README.md` curto com como rodar e como regenerar os cenários.

Depois disso, abra uma proposta (só o plano, sem implementar) da Opção B do README: expor o motor Rust
como wasm com `wasm-bindgen` e trocar o `engine.ts` pelas chamadas do wasm, mantendo a mesma interface
de eventos pra UI não precisar mudar.

Regras: não altere o comportamento do jogo terminal; não duplique dados de cenário à mão; não invente
mecânica nova; qualquer divergência entre o protótipo e o Rust, o Rust ganha — e me avise.
