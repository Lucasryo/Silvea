import type { Id, Instante } from '../../nucleo/tipos';
import { nomeDo, type Achado, type Opcao } from '../mapas/regra';

/** O contrato é docs/API-AREAS.md, em Boca e garganta. As listas são as mesmas de `areas/src/mapas.rs`. */
export type Libera = 'sim' | 'cuidado' | 'nao';
export interface Prova { id: Id; atendimento_id: Id | null; nivel: number; libera: Libera; sinais: string[]; parou_em: string | null; manobra: string | null; nota: string | null; quando: Instante; por: string | null; versao: number }

/** `em` é o ponto do desenho para onde a linha do nome aponta. `lado` diz de que margem ela sai. */
export interface Lugar { v: string; t: string; em: [number, number]; lado: 'e' | 'd'; y: number }
export const LUGARES: Lugar[] = [
  { v: 'nariz', t: 'Nariz', em: [176, 168], lado: 'e', y: 128 },
  { v: 'labios', t: 'Lábios', em: [96, 238], lado: 'e', y: 214 },
  { v: 'dentes', t: 'Dentes', em: [118, 246], lado: 'e', y: 248 },
  { v: 'bochecha', t: 'Bochechas', em: [130, 268], lado: 'e', y: 282 },
  { v: 'mandibula', t: 'Mandíbula', em: [122, 324], lado: 'e', y: 332 },
  { v: 'lingua_ponta', t: 'Ponta da língua', em: [142, 262], lado: 'e', y: 382 },
  { v: 'lingua_dorso', t: 'Dorso da língua', em: [204, 246], lado: 'e', y: 416 },
  { v: 'palato_duro', t: 'Céu da boca', em: [190, 210], lado: 'd', y: 128 },
  { v: 'palato_mole', t: 'Véu', em: [264, 226], lado: 'd', y: 176 },
  { v: 'faringe', t: 'Garganta', em: [316, 268], lado: 'd', y: 238 },
  { v: 'lingua_base', t: 'Base da língua', em: [262, 306], lado: 'd', y: 292 },
  { v: 'epiglote', t: 'Epiglote', em: [287, 334], lado: 'd', y: 340 },
  { v: 'laringe', t: 'Laringe e pregas vocais', em: [268, 408], lado: 'd', y: 400 },
  { v: 'esofago', t: 'Esôfago', em: [318, 456], lado: 'd', y: 456 },
];
export const lugarDe = (v: string): Lugar => LUGARES.find((x) => x.v === v) ?? LUGARES[0]!;
export const TIPOS: Opcao[] = [
  { v: 'forca', t: 'Pouca força' }, { v: 'movimento', t: 'Pouco movimento' }, { v: 'coordenacao', t: 'Fora de tempo' }, { v: 'sensibilidade', t: 'Sente pouco' },
  { v: 'postura', t: 'Postura' }, { v: 'tamanho', t: 'Tamanho ou freio' }, { v: 'sobra', t: 'Sobra comida' }, { v: 'lesao', t: 'Lesão' }, { v: 'dor', t: 'Dor' }, { v: 'outro', t: 'Outro' },
];
/**
 * As consistências do quadro da IDDSI. O número e o nome não mudam: a licença não deixa. O 3 e o 4 são bebida e comida.
 * Os nomes em português são os que a literatura brasileira usa.
 */
export const NIVEIS: { n: number; t: string; comida?: string; bebe: boolean; come: boolean }[] = [
  { n: 0, t: 'Líquido fino', bebe: true, come: false },
  { n: 1, t: 'Ligeiramente espessado', bebe: true, come: false },
  { n: 2, t: 'Levemente espessado', bebe: true, come: false },
  { n: 3, t: 'Moderadamente espessado', comida: 'Liquidificado', bebe: true, come: true },
  { n: 4, t: 'Extremamente espessado', comida: 'Pastoso', bebe: true, come: true },
  { n: 5, t: 'Moído e úmido', bebe: false, come: true },
  { n: 6, t: 'Macio e picado', bebe: false, come: true },
  { n: 7, t: 'Fácil de mastigar ou regular', bebe: false, come: true },
];
export const nomeDoNivel = (n: number): string => { const x = NIVEIS[n]!; return x.comida ? `${x.t} ou ${x.comida.toLowerCase()}` : x.t; };
export const SINAIS: { v: string; t: string }[] = [
  { v: 'tosse', t: 'Tosse' }, { v: 'pigarro', t: 'Pigarro' }, { v: 'voz_molhada', t: 'Voz molhada' }, { v: 'engasgo', t: 'Engasgo' }, { v: 'falta_de_ar', t: 'Falta de ar' },
  { v: 'demora', t: 'Demora a engolir' }, { v: 'varios_goles', t: 'Engole várias vezes' }, { v: 'escapa_labios', t: 'Escapa pelos lábios' }, { v: 'escapa_nariz', t: 'Sai pelo nariz' }, { v: 'sobra_boca', t: 'Sobra na boca' },
];
export const MANOBRAS = ['Queixo para baixo', 'Cabeça virada para o lado', 'Engolir com força', 'Engolir duas vezes', 'Gole pequeno, um de cada vez'];
export const LIBERA: { v: Libera; t: string }[] = [{ v: 'sim', t: 'Libera' }, { v: 'cuidado', t: 'Com cuidado' }, { v: 'nao', t: 'Não libera' }];
export const DIZ_LIBERA: Record<Libera, string> = { sim: 'Liberado', cuidado: 'Com cuidado', nao: 'Não liberado' };

/** A mais nova de cada consistência é a que vale. A lista já chega da mais nova para a mais antiga. */
export function valendo(l: Prova[]): (Prova | undefined)[] {
  return NIVEIS.map((x) => l.find((p) => p.nivel === x.n));
}
const junta = (l: string[]): string => (l.length > 1 ? `${l.slice(0, -1).join(', ')} e ${l.at(-1)}` : (l[0] ?? ''));
/** Onde a gota para, de 0 (lábios) a 1 (fim do esôfago), e por qual dos três caminhos ela vai. */
export function ondePara(lugar: string | null): { rota: 'esofago' | 'laringe' | 'nariz'; ate: number } {
  if (lugar === 'laringe') return { rota: 'laringe', ate: 1 };
  if (lugar === 'nariz') return { rota: 'nariz', ate: 1 };
  const ate: Record<string, number> = { labios: 0.02, dentes: 0.07, bochecha: 0.1, mandibula: 0.1, lingua_ponta: 0.13, palato_duro: 0.24, lingua_dorso: 0.28, palato_mole: 0.4, lingua_base: 0.5, faringe: 0.55, epiglote: 0.6, esofago: 0.86 };
  return { rota: 'esofago', ate: lugar === null ? 1 : (ate[lugar] ?? 1) };
}
/** Quanto a gota demora: o fino corre, o grosso anda. O que se mastiga espera na boca antes. */
export const tempoDe = (nivel: number): { mastiga: number; desce: number } => ({ mastiga: nivel >= 5 ? 500 + (nivel - 4) * 350 : 0, desce: 1500 + Math.min(nivel, 5) * 260 });

/** O texto que vai para a evolução. Diz só o que foi marcado. */
export function emTexto(provas: Prova[], achados: Achado[], atendimento: Id | null): string {
  const t: string[] = [];
  const de = provas.filter((p) => !atendimento || p.atendimento_id === atendimento);
  for (const p of valendo(de.length ? de : provas).filter((x) => x !== undefined)) {
    const s = p.sinais.map((v) => SINAIS.find((x) => x.v === v)?.t.toLowerCase()).filter((x) => x !== undefined);
    t.push(`IDDSI ${p.nivel}, ${nomeDoNivel(p.nivel).toLowerCase()}: ${DIZ_LIBERA[p.libera].toLowerCase()}${s.length ? `, com ${junta(s)}` : ', sem sinal'}${p.parou_em ? `; sobra em ${lugarDe(p.parou_em).t.toLowerCase()}` : ''}${p.manobra ? `. Manobra: ${p.manobra.toLowerCase()}` : ''}.`);
  }
  const a = achados.filter((x) => x.situacao === 'aberto').map((x) => `${lugarDe(x.lugar).t}: ${nomeDo(x, TIPOS).toLowerCase()}`);
  if (a.length) t.push(`${a.join('. ')}.`);
  return t.join('\n');
}
