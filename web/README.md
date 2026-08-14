# rogueFoot — frontend web

Versão jogável no browser do rogueFoot (o jogo de terminal em Rust continua
intocado em `../src`). Vite + React + TypeScript, sem backend: as regras rodam
em JS e o progresso fica em `localStorage`.

## Rodar

```bash
npm install
npm run dev
```

Abre em `http://localhost:5173`. Outros comandos:

| Comando | O que faz |
| --- | --- |
| `npm run dev` | servidor de desenvolvimento (regenera os cenários antes) |
| `npm run build` | `tsc --noEmit` + build de produção em `dist/` |
| `npm run preview` | serve o build de produção |
| `npm test` | testes do motor (vitest) |
| `npm run gen:scenarios` | regenera `src/scenarios.js` a partir do Rust |

## Cenários: o Rust é a fonte da verdade

`src/scenarios.js` é **gerado** — está no `.gitignore` e nunca deve ser editado à
mão. Ele sai de `../src/match_director.rs` via:

```bash
npm run gen:scenarios
```

que é o mesmo que `node ../tools/extract_scenarios.mjs ../src/match_director.rs src/scenarios.js`.
`dev`, `build` e `test` já rodam isso automaticamente (scripts `pre*`), então
mexer nos cenários do Rust basta — o JS acompanha. A saída esperada hoje é:

```
12 cenários · 86 ações · 5 passos encadeados · 12 linhas de comentário
```

(86 = ações de topo **mais** as dos passos encadeados; são 61 no primeiro nível.)

A tipagem do arquivo gerado fica em `src/scenarios.d.ts`.

## Estrutura

```
src/
├── engine.ts        # regras portadas do Rust: funções puras + GameEngine
├── engine.test.ts   # testes espelhando tests/*.rs e os testes in-file do Rust
├── types.ts         # tipos espelhando as structs do Rust
├── scenarios.js     # GERADO — banco de cenários
├── hotkeys.tsx      # teclado 1–9 + Enter
├── styles.css       # tokens de design e classes
├── App.tsx          # roteamento de telas e relógio da partida
├── components/      # Header, ListButton, Dots
└── screens/         # as 10 telas do handoff
```

`engine.ts` não importa React nem toca no DOM: recebe um `rng` e um `StoragePort`
por injeção, o que deixa tudo testável e prepara a troca por wasm (ver
`../PROPOSTA_WASM.md`).

## Regras duplicadas — atenção

Enquanto o motor for JS, cada fórmula existe em dois lugares. Se mexer em
`resolution.rs`, `outcome_translator.rs`, `data_config.rs`, `progression.rs`,
`season.rs` ou `achievements.rs`, atualize `engine.ts` e rode `npm test` — os
testes daqui são os mesmos números dos testes do Rust. **Divergência entre os
dois: o Rust ganha.**

## Persistência

Três chaves em `localStorage`, com o mesmo shape do `SaveData`/`MetaProfile` de
`../src/persistence.rs`:

- `roguefoot.run.v1` — run ativa (`position`, `attributes`, `skills`,
  `experience`, `season`). `season.results[]` é adição do frontend, para os pips
  do calendário.
- `roguefoot.meta.v1` — achievements e carreira.
- `roguefoot.settings.v1` — velocidade e detalhe dos dados.

A run é apagada quando a temporada acaba (promovido, demitido ou alvo perdido) —
é um roguelike.

## Diferenças conscientes em relação ao terminal

- A resolução espera o clique em `RESUME MATCH →` (no Rust o relógio volta
  sozinho) — dá tempo de ler o resultado.
- O fim de temporada vira tela com `NEW CAMPAIGN` / `main menu`, em vez do
  `AppExit` do `season_conclusion_system`.
- O relógio pausa em `visibilitychange: hidden` e retoma quando a aba volta.
