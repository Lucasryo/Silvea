/**
 * Os artigos do site: uma pergunta de rotina da clínica por página, sem norma. O que depende de lei ou conselho é guia,
 * em `site-guias.mjs`. Os temas vêm da lista-mestra, e só entra o que está liberado lá.
 * Cada um tem texto próprio: `artigos.test.ts` falha se uma frase se repetir em outra página ou se dois artigos ficarem
 * parecidos demais. A paisagem de cada um nasce em `ferramentas/vitrine_artigos.py`.
 */
import casa from './artigos/casa.mjs';
import medica from './artigos/medica.mjs';
import odonto from './artigos/odonto.mjs';
import veterinaria from './artigos/veterinaria.mjs';
import terapias from './artigos/terapias.mjs';

/** O dia em que os artigos foram escritos ou revistos. Vai na página e no mapa do site. */
export const ESCRITO = '2026-12-29';
export const ARTIGOS = [...casa, ...medica, ...odonto, ...veterinaria, ...terapias];
