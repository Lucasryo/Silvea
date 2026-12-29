/**
 * Os artigos do site: uma pergunta de rotina da clínica por página. Os temas vêm da lista-mestra: cada um tem página
 * própria ou, se a pergunta já tem resposta em outra, um desvio em `site-desvios.mjs`.
 * Artigo que cita norma ou fato de saúde traz `fontes`, só com o que foi lido no texto da própria fonte. O que fala de
 * atendimento leva `saude`, e a página diz que trata de registro e organização, nunca de conduta.
 * Cada um tem texto próprio: `artigos.test.ts` falha se uma frase se repetir em outra página ou se dois artigos ficarem
 * parecidos demais. A paisagem de cada um nasce em `ferramentas/vitrine_artigos.py`.
 */
import casa from './artigos/casa.mjs';
import casaMais from './artigos/casa-mais.mjs';
import medica from './artigos/medica.mjs';
import medicaMais from './artigos/medica-mais.mjs';
import odonto from './artigos/odonto.mjs';
import odontoMais from './artigos/odonto-mais.mjs';
import veterinaria from './artigos/veterinaria.mjs';
import veterinariaMais from './artigos/veterinaria-mais.mjs';
import terapias from './artigos/terapias.mjs';
import estetica from './artigos/estetica.mjs';
import fisioterapia from './artigos/fisioterapia.mjs';
import fono from './artigos/fono.mjs';
import nutricao from './artigos/nutricao.mjs';
import podologia from './artigos/podologia.mjs';
import psicologia from './artigos/psicologia.mjs';
import terapiaOcupacional from './artigos/terapia-ocupacional.mjs';

/** O dia em que os artigos foram escritos ou revistos. Vai na página e no mapa do site. */
export const ESCRITO = '2026-12-29';
export const ARTIGOS = [
  ...casa, ...casaMais, ...medica, ...medicaMais, ...odonto, ...odontoMais, ...veterinaria, ...veterinariaMais, ...terapias,
  ...estetica, ...fisioterapia, ...fono, ...nutricao, ...podologia, ...psicologia, ...terapiaOcupacional,
];
