/**
 * O texto de reserva dos lugares que o painel manda: `src/vitrine/no-site.json` e `empresa.json`. No ar ele só aparece se o
 * painel não responder. Quem escreve frase com plano, número de pessoas ou dado da empresa pede o pedaço aqui, nunca à mão.
 */
import { readFileSync } from 'node:fs';
import { WHATSAPP } from '../src/vitrine/contato.ts';
import { marca, pedacos } from './site-planos.mjs';

const le = (nome) => JSON.parse(readFileSync(new URL(`../src/vitrine/${nome}.json`, import.meta.url), 'utf8'));
export const PLANOS = le('no-site').map((p) => ({ preco: 0, pessoa: null, ...p }));
export const EMPRESA = le('empresa');
export const RESERVA = { ...pedacos({ planos: PLANOS, empresa: EMPRESA }), oferta: '', whatsapp: WHATSAPP };

/** Um lugar da página que muda com o painel. O segundo diz como ele entra: `html`, `cru` ou `json`; sem nada, é frase. */
export function agora(nome, como = '') {
  if (RESERVA[nome] === undefined) throw new Error(`site: não há pedaço com o nome ${nome}`);
  return marca(nome, RESERVA[nome], como);
}
