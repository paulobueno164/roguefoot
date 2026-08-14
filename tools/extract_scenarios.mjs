#!/usr/bin/env node
// Gera scenarios.js a partir de src/match_director.rs — sem editar o Rust.
// Uso: node tools/extract_scenarios.mjs src/match_director.rs web/src/scenarios.js
//
// Parseia os literais Rust de build_default_scenarios() (Opportunity,
// OpportunityAction, PrecursorLeadup::new, PrecursorActionAdjustment) e emite
// window.ROGUEFOOT_DATA = { SCENARIOS, COMMENTARY }.
// Rode sempre que mexer em cenários/ações/lead-ups no Rust: a fonte da verdade
// continua sendo o .rs, o JS é derivado.

import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname } from 'node:path';

const [, , inPath = 'src/match_director.rs', outPath = 'web/src/scenarios.js'] = process.argv;
const src = readFileSync(inPath, 'utf8');

const start = src.indexOf('pub fn build_default_scenarios() -> Vec<Opportunity> {');
if (start < 0) throw new Error('build_default_scenarios() não encontrada em ' + inPath);
const s = src.slice(src.indexOf('vec![', start));
let i = 0;

function ws() {
  for (;;) {
    while (i < s.length && /\s/.test(s[i])) i++;
    if (s[i] === '/' && s[i + 1] === '/') { while (i < s.length && s[i] !== '\n') i++; continue; }
    break;
  }
}
function parseString() {
  i++; let out = '';
  while (s[i] !== '"') {
    if (s[i] === '\\') { const c = s[i + 1]; out += c === 'n' ? '\n' : c === 't' ? '\t' : c; i += 2; }
    else out += s[i++];
  }
  i++; ws();
  if (s.startsWith('.to_string()', i)) i += 12;
  return out;
}
function parseList(closer) {
  const arr = [];
  for (;;) {
    ws();
    if (s[i] === closer) { i++; break; }
    arr.push(parseValue());
    ws();
    if (s[i] === ',') i++;
  }
  return arr;
}
function parseFields() {
  const obj = {};
  for (;;) {
    ws();
    if (s[i] === '}') { i++; break; }
    let k = '';
    while (/[A-Za-z0-9_]/.test(s[i])) k += s[i++];
    ws();
    if (s[i] !== ':') throw new Error('esperava ":" perto de: ' + s.slice(i - 60, i + 40));
    i++;
    obj[k] = parseValue();
    ws();
    if (s[i] === ',') i++;
  }
  return obj;
}
function parseValue() {
  ws();
  const c = s[i];
  if (c === '"') return parseString();
  if (c === '-' || /[0-9]/.test(c)) {
    let n = '';
    while (/[-0-9.]/.test(s[i])) n += s[i++];
    return parseFloat(n);
  }
  let path = '';
  while (/[A-Za-z0-9_:!]/.test(s[i])) path += s[i++];
  if (path === 'true') return true;
  if (path === 'false') return false;
  if (path === 'None') return null;
  if (path === 'vec!') { ws(); i++; return parseList(']'); }
  if (path === 'Some' || path === 'Box::new') { ws(); i++; const v = parseValue(); ws(); i++; return v; }
  if (path === 'PrecursorLeadup::new') {
    ws(); i++;
    const a = parseList(')');
    return { id: a[0], title: a[1], narrative: a[2], action_adjustments: a[3] };
  }
  ws();
  if (s[i] === '{') { i++; const o = parseFields(); o.__type = path; return o; }
  if (path.includes('::')) return path.split('::').pop(); // AttributeType::Vision -> "Vision"
  return path;
}

ws();
if (!s.startsWith('vec!', i)) throw new Error('vec![ inicial não encontrado');
i += 4; ws(); i++;
const SCENARIOS = parseList(']');

const cm = src.slice(src.indexOf('const BACKGROUND_COMMENTARY'));
const COMMENTARY = [...cm.slice(0, cm.indexOf('];')).matchAll(/"([^"]*)"/g)].map(m => m[1]);

let actions = 0, chains = 0;
const walk = (o) => {
  for (const a of o.actions || []) {
    actions++;
    if (a.next_step) { chains++; walk(a.next_step); }
    if (a.critical_next_step) { chains++; walk(a.critical_next_step); }
  }
};
SCENARIOS.forEach(walk);

mkdirSync(dirname(outPath), { recursive: true });
writeFileSync(outPath,
  '// GERADO por tools/extract_scenarios.mjs a partir de ' + inPath + ' — não editar à mão.\n' +
  'export const SCENARIOS = ' + JSON.stringify(SCENARIOS) + ';\n' +
  'export const COMMENTARY = ' + JSON.stringify(COMMENTARY) + ';\n'
);

console.log(`ok → ${outPath}\n  ${SCENARIOS.length} cenários · ${actions} ações · ${chains} passos encadeados · ${COMMENTARY.length} linhas de comentário`);
