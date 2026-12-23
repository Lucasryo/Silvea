/** Regiões, achados, escore e pontos de exame do cão e do gato. As medidas do lugar são as da folha de `ferramentas/bicho3d.py`. */
import type { Ponto } from '../../../corpo/dados';
import type { Marca } from '../../../nucleo/tipos';
import type { Esp3d } from './modelo';

export type Lado = 'direito' | 'esquerdo';
/** O achado do animal na forma da marca. Só a dor tem número: nos outros `forca` vai nula, para o papel não dizer "dor 0". */
export type Achado = Omit<Marca, 'forca'> & { forca: number | null };

const naCena = (z: number, y: number, x: number): Ponto => [x / 1000, (970 - y) / 1000, (640 - z) / 1000];
/** nome, grupo, lugares (z, y, x, raio). Vale o lugar mais perto, descontado o raio. */
type Lugar = [nome: string, grupo: string, centro: boolean, onde: number[][]];
const G = ['Cabeça e pescoço', 'Tronco', 'Membro da frente', 'Membro de trás'];
const CAO: Lugar[] = [
  ['focinho', G[0]!, true, [[60, 212, 0, 24], [104, 206, 0, 30], [138, 202, 0, 30]]], ['boca', G[0]!, true, [[76, 250, 0, 14], [120, 254, 20, 14], [165, 250, 34, 12]]], ['olho', G[0]!, false, [[158, 183, 48, 13]]],
  ['orelha', G[0]!, false, [[234, 158, 74, 30], [224, 205, 82, 30], [213, 245, 78, 16]]], ['cabeça', G[0]!, true, [[205, 130, 0, 50], [240, 125, 0, 50], [200, 210, 55, 22]]], ['pescoço', G[0]!, true, [[290, 200, 0, 50], [300, 270, 0, 70], [350, 350, 0, 75]]],
  ['peito', G[1]!, true, [[325, 460, 0, 40], [370, 545, 0, 40], [450, 600, 0, 30]]], ['tórax', G[1]!, false, [[500, 400, 90, 55], [520, 500, 100, 55], [610, 430, 100, 60], [610, 530, 90, 55], [690, 420, 95, 40]]], ['coluna, no tórax', G[1]!, true, [[440, 305, 0, 26], [520, 308, 0, 26], [620, 312, 0, 26]]],
  ['coluna, na lombar', G[1]!, true, [[720, 312, 0, 26], [780, 308, 0, 26], [850, 304, 0, 26]]], ['abdome', G[1]!, false, [[760, 440, 85, 55], [820, 430, 80, 50], [740, 545, 30, 40], [820, 520, 25, 40]]], ['garupa', G[1]!, true, [[915, 306, 0, 26], [955, 312, 0, 24]]],
  ['cauda', G[1]!, true, [[1040, 372, 0, 20], [1100, 430, 0, 18], [1150, 506, 0, 16], [1194, 572, 0, 12], [1250, 612, 0, 6]]],
  ['ombro', G[2]!, false, [[420, 360, 75, 35], [370, 465, 95, 38]]], ['braço', G[2]!, false, [[410, 545, 100, 34]]], ['cotovelo', G[2]!, false, [[436, 626, 90, 24]]], ['antebraço', G[2]!, false, [[420, 700, 80, 24], [420, 770, 74, 20]]], ['carpo', G[2]!, false, [[422, 846, 72, 18]]], ['pata da frente', G[2]!, false, [[408, 900, 70, 18], [375, 945, 70, 20]]],
  ['quadril', G[3]!, false, [[940, 385, 85, 35]]], ['coxa', G[3]!, false, [[930, 480, 95, 50], [955, 560, 90, 36]]], ['joelho', G[3]!, false, [[888, 595, 92, 28]]], ['perna', G[3]!, false, [[940, 670, 88, 30], [975, 735, 78, 20]]], ['jarrete', G[3]!, false, [[1026, 792, 70, 20]]], ['pata de trás', G[3]!, false, [[1014, 880, 68, 18], [980, 945, 68, 20]]],
];
const GATO: Lugar[] = [
  ['focinho', G[0]!, true, [[158, 446, 0, 18], [178, 440, 0, 16]]], ['boca', G[0]!, true, [[162, 474, 0, 12], [185, 478, 20, 12]]], ['olho', G[0]!, false, [[178, 419, 42, 16]]], ['orelha', G[0]!, false, [[262, 372, 50, 18], [266, 335, 58, 18], [270, 305, 62, 12]]],
  ['cabeça', G[0]!, true, [[215, 375, 0, 40], [260, 370, 0, 40], [225, 450, 60, 26]]], ['pescoço', G[0]!, true, [[310, 430, 0, 34], [325, 510, 0, 62], [370, 500, 0, 40]]],
  ['peito', G[1]!, true, [[345, 620, 0, 38], [390, 690, 0, 34], [460, 712, 0, 24]]], ['tórax', G[1]!, false, [[510, 570, 75, 45], [530, 650, 82, 45], [620, 570, 80, 50], [620, 660, 80, 45], [690, 580, 80, 36]]], ['coluna, no tórax', G[1]!, true, [[450, 486, 0, 22], [540, 484, 0, 22], [630, 482, 0, 22]]],
  ['coluna, na lombar', G[1]!, true, [[720, 476, 0, 22], [790, 470, 0, 22], [850, 468, 0, 22]]], ['abdome', G[1]!, false, [[760, 600, 82, 48], [810, 590, 78, 44], [740, 706, 25, 34], [830, 700, 25, 34]]], ['garupa', G[1]!, true, [[905, 474, 0, 22], [935, 484, 0, 20]]],
  ['cauda', G[1]!, true, [[990, 520, 0, 20], [1052, 566, 0, 20], [1098, 640, 0, 20], [1140, 722, 0, 20], [1196, 784, 0, 20], [1262, 796, 0, 20], [1318, 760, 0, 18], [1355, 690, 0, 14]]],
  ['ombro', G[2]!, false, [[430, 530, 65, 30], [382, 618, 84, 34]]], ['braço', G[2]!, false, [[415, 685, 86, 30]]], ['cotovelo', G[2]!, false, [[448, 740, 78, 24]]], ['antebraço', G[2]!, false, [[434, 800, 74, 24], [426, 855, 70, 20]]], ['carpo', G[2]!, false, [[420, 906, 62, 18]]], ['pata da frente', G[2]!, false, [[380, 945, 58, 24]]],
  ['quadril', G[3]!, false, [[905, 545, 76, 32]]], ['coxa', G[3]!, false, [[885, 630, 88, 48], [905, 705, 84, 34]]], ['joelho', G[3]!, false, [[838, 724, 86, 28]]], ['perna', G[3]!, false, [[884, 786, 80, 28], [925, 830, 72, 18]]], ['jarrete', G[3]!, false, [[976, 852, 62, 20]]], ['pata de trás', G[3]!, false, [[955, 905, 60, 18], [912, 945, 58, 24]]],
];
export const LUGARES: Record<Esp3d, Lugar[]> = { cao: CAO, gato: GATO };

/** Que região é esta. O lado direito do animal é x negativo, o mesmo do corpo humano. No meio do corpo, sem lado. */
export function regiaoDe(esp: Esp3d, [x, y, z]: Ponto): { regiao: string; lado: Lado | null } {
  const a = Math.abs(x);
  let r: Lugar = LUGARES[esp][0]!;
  let d = 9;
  for (const l of LUGARES[esp]) {
    for (const o of l[3]) {
      const p = naCena(o[0]!, o[1]!, o[2]!);
      const e = Math.hypot(a - p[0], y - p[1], z - p[2]) - o[3]! / 1000;
      if (e < d) {
        d = e;
        r = l;
      }
    }
  }
  return { regiao: r[0], lado: r[0] === 'cauda' || a < (r[2] ? 0.03 : 0.012) ? null : x < 0 ? 'direito' : 'esquerdo' };
}
/** Um ponto da região para quem escolheu pela lista ou para a marca que veio sem ponto. */
export function pontoDaRegiao(esp: Esp3d, regiao: string, lado: string | null): Ponto | null {
  const l = LUGARES[esp].find((x) => x[0] === regiao);
  if (!l) return null;
  const o = l[3][Math.min(1, l[3].length - 1)]!;
  const p = naCena(o[0]!, o[1]! - (l[2] && o[2] === 0 ? o[3]! * 0.9 : 0), (Math.abs(o[2]!) || (lado ? o[3]! : 0)) + (l[2] ? 0 : o[3]! * 0.5));
  return [lado === 'direito' ? -p[0] : p[0], p[1], p[2]];
}
export const NO_CORPO = 'pele, no corpo todo';

export interface NaLista { nome: string; temLado: boolean }
const lista = (t: string): NaLista[] => t.split(', ').map((n) => ({ nome: n.replace('*', ''), temLado: n.endsWith('*') }));
/** Estas espécies ainda não têm desenho: a lista diz o nome do lugar, e a marca vale do mesmo jeito. Asterisco: tem lado. */
const SEM_DESENHO: Record<string, [string, string][]> = {
  ave: [['Cabeça e pescoço', 'bico, narinas, olho*, cabeça, papo, pescoço'], ['Corpo', 'peito, dorso, abdome, cloaca, asa*, penas, cauda'], ['Pernas', 'coxa*, perna*, pé*, unhas']],
  coelho: [['Cabeça e pescoço', 'focinho, dentes, olho*, orelha*, pescoço'], ['Tronco', 'tórax*, abdome*, dorso, períneo, cauda'], ['Membros', 'membro da frente*, pata da frente*, membro de trás*, jarrete*, pata de trás*']],
  roedor: [['Cabeça e pescoço', 'focinho, dentes, olho*, orelha*, bochecha*, pescoço'], ['Tronco', 'tórax*, abdome*, dorso, períneo, cauda'], ['Membros', 'pata da frente*, pata de trás*']],
  reptil: [['Cabeça', 'boca, narinas, olho*, cabeça'], ['Corpo', 'pescoço, dorso, casco, ventre, cloaca, cauda'], ['Membros', 'membro da frente*, membro de trás*, unhas']],
  cavalo: [['Cabeça e pescoço', 'boca, narina*, olho*, orelha*, ganacha*, pescoço*'], ['Tronco', 'cernelha, peito, tórax*, dorso, lombo, flanco*, abdome*, garupa, cauda'], ['Membro da frente', 'espádua*, braço*, joelho da frente*, canela da frente*, boleto da frente*, quartela da frente*, casco da frente*'], ['Membro de trás', 'coxa*, soldra*, jarrete*, canela de trás*, boleto de trás*, quartela de trás*, casco de trás*']],
  bovino: [['Cabeça e pescoço', 'focinho, boca, olho*, orelha*, chifre*, pescoço, barbela'], ['Tronco', 'tórax*, dorso, flanco*, abdome*, garupa, úbere, cauda'], ['Membros', 'membro da frente*, casco da frente*, membro de trás*, jarrete*, casco de trás*']],
  outro: [['Corpo', 'cabeça, pescoço, tronco*, abdome*, dorso, cauda'], ['Membros', 'membro da frente*, membro de trás*']],
};
export const tem3d = (e: string): e is Esp3d => e === 'cao' || e === 'gato';
export function regioesDe(e: string): { grupo: string; itens: NaLista[] }[] {
  if (!tem3d(e)) return (SEM_DESENHO[e] ?? SEM_DESENHO.outro!).map(([grupo, t]) => ({ grupo, itens: lista(t) }));
  return G.map((grupo) => ({ grupo, itens: LUGARES[e].filter((l) => l[1] === grupo).map((l) => ({ nome: l[0], temLado: !l[2] })) }));
}

export interface TipoAchado { k: string; nome: string; mais?: 'dor' | 'tamanho' | 'quanto' }
export const TIPOS: TipoAchado[] = [
  { k: 'dor', nome: 'Dor', mais: 'dor' }, { k: 'ferida', nome: 'Ferida' }, { k: 'inchaco', nome: 'Inchaço', mais: 'quanto' }, { k: 'nodulo', nome: 'Nódulo', mais: 'tamanho' },
  { k: 'coceira', nome: 'Coceira', mais: 'quanto' }, { k: 'pelo', nome: 'Queda de pelo', mais: 'quanto' }, { k: 'manca', nome: 'Claudicação', mais: 'quanto' }, { k: 'parasita', nome: 'Parasita' },
];
export const QUANTO = ['leve', 'moderada', 'forte'];
/** O tipo guardado já é a frase do prontuário: "Nódulo de 2,5 cm", "Coceira forte". */
export function escreveTipo(k: string | null, mais: string): string | null {
  const t = TIPOS.find((x) => x.k === k);
  if (!t) return null;
  if (t.mais === 'tamanho') return mais ? `${t.nome} de ${mais} cm` : t.nome;
  return t.mais === 'quanto' && mais ? `${t.nome} ${k === 'inchaco' && mais === 'moderada' ? 'moderado' : mais}` : t.nome;
}
export function leTipo(tipo: string | null): { k: string | null; mais: string } {
  const t = TIPOS.find((x) => tipo?.startsWith(x.nome));
  if (!t) return { k: null, mais: '' };
  const r = tipo!.slice(t.nome.length).replace(' de ', '').replace(' cm', '').trim();
  return { k: t.k, mais: r === 'moderado' ? 'moderada' : r };
}
/** Aceita 2,5 e 2.5. Fora de 0,1 a 60 cm não é medida de nódulo. */
export function centimetros(t: string): string | null {
  const n = Number(t.trim().replace(',', '.'));
  return t.trim() && n >= 0.1 && n <= 60 ? String(Math.round(n * 10) / 10).replace('.', ',') : null;
}
export const ehDor = (m: Pick<Achado, 'tipo'>): boolean => leTipo(m.tipo).k === 'dor';
/** Uma linha de prontuário: "Joelho, lado esquerdo: dor 6 de 10, há 1 semana". */
export function fraseDoAchado(m: Achado): string {
  const nome = m.regiao[0]!.toUpperCase() + m.regiao.slice(1) + (m.lado ? `, lado ${m.lado}` : '');
  const r = [m.forca !== null && ehDor(m) ? `dor ${m.forca} de 10` : m.tipo?.toLowerCase(), m.desde, m.nota].filter(Boolean).join(', ');
  return r ? `${nome}: ${r}` : nome;
}

export interface Orgao { k: string; nome: string; cor: Ponto }
export const ORGAOS: Orgao[] = [
  { k: 'coracao', nome: 'Coração', cor: [0.8, 0.24, 0.21] }, { k: 'pulmao', nome: 'Pulmões', cor: [0.92, 0.66, 0.62] }, { k: 'figado', nome: 'Fígado', cor: [0.62, 0.28, 0.22] }, { k: 'estomago', nome: 'Estômago', cor: [0.9, 0.58, 0.47] },
  { k: 'baco', nome: 'Baço', cor: [0.55, 0.24, 0.34] }, { k: 'rins', nome: 'Rins', cor: [0.7, 0.33, 0.27] }, { k: 'intestino', nome: 'Intestino', cor: [0.95, 0.75, 0.67] }, { k: 'bexiga', nome: 'Bexiga', cor: [0.95, 0.76, 0.34] },
];
export const orgaoDe = (k: string | null): Orgao | undefined => ORGAOS.find((o) => o.k === k);
export const orgaoPeloNome = (n: string): Orgao | undefined => ORGAOS.find((o) => o.nome.toLowerCase() === n);

/** O que se vê e o que se sente em cada nota, em palavras nossas, a partir das tabelas da WSAVA. */
interface Nota { ve: string; sente: string }
export const FONTE_ESCORE: Record<Esp3d, string> = { cao: 'https://wsava.org/wp-content/uploads/2020/01/Body-Condition-Score-Dog.pdf', gato: 'https://wsava.org/wp-content/uploads/2020/01/Cat-Body-Condition-Scoring-2017.pdf' };
export const ESCORE: Record<Esp3d, Nota[]> = {
  cao: [
    { ve: 'Costelas, lombar e bacia aparecem de longe. O músculo já diminuiu muito.', sente: 'Osso logo abaixo da pele, sem gordura nenhuma.' },
    { ve: 'Costelas, lombar e bacia são fáceis de ver, e outros ossos começam a marcar.', sente: 'Nenhuma gordura. Um pouco menos de músculo.' },
    { ve: 'A ponta das vértebras da lombar aparece e a bacia começa a marcar. Cintura e barriga recolhida bem claras.', sente: 'Costelas muito fáceis de achar, sem gordura por cima.' },
    { ve: 'De cima, a cintura é fácil de notar. De lado, a barriga sobe.', sente: 'Costelas fáceis de achar, com gordura mínima.' },
    { ve: 'De cima, há cintura atrás das costelas. De lado, a barriga sobe.', sente: 'Costelas ao toque, sem gordura a mais.' },
    { ve: 'De cima, a cintura existe, mas não chama atenção. De lado, a barriga ainda sobe.', sente: 'Costelas com um pouco de gordura a mais.' },
    { ve: 'A cintura quase some. Há gordura na lombar e na base da cauda. A barriga ainda pode subir.', sente: 'Costelas difíceis de achar sob a gordura.' },
    { ve: 'Sem cintura, e a barriga não sobe. Muita gordura na lombar e na base da cauda.', sente: 'Costelas só com pressão forte, ou nem assim.' },
    { ve: 'Sem cintura, com a barriga aumentada. Gordura também no pescoço e nas patas.', sente: 'Gordura muito grossa no tórax, na coluna e na base da cauda.' },
  ],
  gato: [
    { ve: 'Costelas à vista no pelo curto. A barriga sobe muito.', sente: 'Nenhuma gordura. Lombar e bacia fáceis de achar.' },
    { ve: 'Costelas fáceis de ver no pelo curto e lombar marcada. A barriga sobe bem.', sente: 'Nenhuma gordura.' },
    { ve: 'Cintura clara atrás das costelas e lombar marcada.', sente: 'Costelas fáceis de achar, com gordura mínima. Pouca gordura na barriga.' },
    { ve: 'Dá para notar a cintura atrás das costelas. A barriga sobe de leve.', sente: 'Costelas com gordura mínima. Sem bolsa de gordura na barriga.' },
    { ve: 'Bem proporcionado, com cintura atrás das costelas.', sente: 'Costelas com uma camada fina de gordura. Bolsa da barriga mínima.' },
    { ve: 'Cintura e bolsa da barriga existem, sem chamar atenção. A barriga não sobe.', sente: 'Costelas com um pouco de gordura a mais.' },
    { ve: 'Cintura difícil de notar e barriga arredondada.', sente: 'Costelas difíceis de achar. Bolsa de gordura moderada na barriga.' },
    { ve: 'Sem cintura. Barriga redonda, com a bolsa saliente, e gordura na lombar.', sente: 'Costelas não se acham sob a gordura.' },
    { ve: 'Sem cintura, com a barriga distendida. Muita gordura na lombar, na face e nas patas.', sente: 'Costelas não se acham sob a gordura pesada.' },
  ],
};
export const faixa = (e: Esp3d, n: number): string => (n < (e === 'cao' ? 4 : 5) ? 'Abaixo do ideal' : n <= 5 ? 'Ideal' : 'Acima do ideal');

export interface PontoUtil { k: string; nome: string; curto: string; texto: string; p: Ponto; g: number; inc: number; fontes: { t: string; url: string }[] }
const MSD = { t: 'MSD Veterinary Manual, exame do coração', url: 'https://www.msdvetmanual.com/veterinary/circulatory-system/diagnosis-of-heart-disease/diagnosis-of-heart-disease-in-animals' };
const DURHAM = { t: 'dvm360, Durham, ausculta cardíaca', url: 'https://dvm360.com/view/veterinary-cardiac-auscultation-made-easy' };
const VT = { t: 'Virginia Tech, injeções em cães e gatos', url: 'https://www.research.vt.edu/content/dam/ouv_vt_edu/sops/small-animal/sop-dogs-and-cats-injections.pdf' };
const AAFP = { t: 'AAHA e AAFP, vacinação de gatos, 2020', url: 'https://pmc.ncbi.nlm.nih.gov/articles/PMC11135662/' };
const VOLUME = 'Puxe o êmbolo antes: não pode vir sangue. Até 2 ml por ponto no gato e no cão pequeno, até 5 ml no cão médio e grande.';
/** Só entra ponto com fonte publicada. */
export const PONTOS: Record<Esp3d, PontoUtil[]> = {
  cao: [
    { k: 'ouve-e', nome: 'Ouvir o coração, lado esquerdo', curto: 'Coração', texto: 'Ache com a mão a batida da ponta do coração e ponha o estetoscópio em cima: é a área mitral, em geral entre o quinto e o sexto espaço das costelas. Um espaço para a frente e para cima fica a aórtica.', p: naCena(538, 555, 92), g: -1.35, inc: 0.02, fontes: [MSD, DURHAM] },
    { k: 'ouve-d', nome: 'Ouvir o coração, lado direito', curto: 'Coração, direito', texto: 'Do lado direito, em frente à área mitral, fica a tricúspide.', p: naCena(530, 545, -92), g: 1.35, inc: 0.02, fontes: [DURHAM] },
    { k: 'pulso', nome: 'Pulso femoral', curto: 'Pulso', texto: 'Na artéria femoral, por dentro da coxa, no alto. Aperte e alivie devagar até sentir o pulso mais forte.', p: naCena(905, 500, 34), g: 0.5, inc: -0.32, fontes: [MSD] },
    { k: 'sc', nome: 'Subcutâneo', curto: 'Subcutâneo', texto: 'Parte de cima do pescoço, entre as escápulas ou a parede do tórax. Levante uma prega de pele e entre pela base dela.', p: naCena(470, 304, 14), g: -1.1, inc: 0.55, fontes: [VT] },
    { k: 'im-coxa', nome: 'Intramuscular, quadríceps', curto: 'Quadríceps', texto: `Na frente do fêmur, na metade de cima do músculo. ${VOLUME}`, p: naCena(868, 490, 98), g: -1.2, inc: 0.05, fontes: [VT] },
    { k: 'im-lombar', nome: 'Intramuscular, lombar', curto: 'Lombar', texto: `Ao lado da coluna, da terceira à quinta vértebra lombar. ${VOLUME}`, p: naCena(795, 325, 42), g: -1.2, inc: 0.6, fontes: [VT] },
    { k: 'im-braco', nome: 'Intramuscular, tríceps', curto: 'Tríceps', texto: `Atrás do ombro, na metade de cima do músculo. ${VOLUME}`, p: naCena(455, 470, 108), g: -1.4, inc: 0.05, fontes: [VT] },
  ],
  gato: [
    { k: 'ouve-e', nome: 'Ouvir o coração, lado esquerdo', curto: 'Coração', texto: 'Ache com a mão a batida da ponta do coração, do lado esquerdo, e ponha o estetoscópio em cima. Depois vá para a frente e para cima, e ouça também do lado direito.', p: naCena(538, 686, 72), g: -1.35, inc: 0.02, fontes: [MSD] },
    { k: 'pulso', nome: 'Pulso femoral', curto: 'Pulso', texto: 'Na artéria femoral, por dentro da coxa, no alto. Aperte e alivie devagar até sentir o pulso mais forte.', p: naCena(872, 690, 32), g: 0.5, inc: -0.3, fontes: [MSD] },
    { k: 'sc', nome: 'Subcutâneo', curto: 'Subcutâneo', texto: 'Parte de cima do pescoço ou a parede do tórax. Levante uma prega de pele e entre pela base dela. Vacina não vai entre as escápulas.', p: naCena(600, 560, 92), g: -1.3, inc: 0.2, fontes: [VT, AAFP] },
    { k: 'vacina', nome: 'Vacina no gato', curto: 'Vacina', texto: 'Na parte de baixo do membro, longe do tronco. Se aparecer um sarcoma no local, dá para operar com margem.', p: naCena(420, 868, 78), g: -1.2, inc: 0.05, fontes: [AAFP] },
    { k: 'im-coxa', nome: 'Intramuscular, quadríceps', curto: 'Quadríceps', texto: `Na frente do fêmur, na metade de cima do músculo. ${VOLUME}`, p: naCena(822, 640, 86), g: -1.2, inc: 0.05, fontes: [VT] },
    { k: 'im-lombar', nome: 'Intramuscular, lombar', curto: 'Lombar', texto: `Ao lado da coluna, da terceira à quinta vértebra lombar. ${VOLUME}`, p: naCena(790, 482, 36), g: -1.2, inc: 0.6, fontes: [VT] },
    { k: 'im-braco', nome: 'Intramuscular, tríceps', curto: 'Tríceps', texto: `Atrás do ombro, na metade de cima do músculo. ${VOLUME}`, p: naCena(462, 625, 92), g: -1.4, inc: 0.05, fontes: [VT] },
  ],
};
/** `null`, vazio ou palavra que não conhecemos vira médio. */
export const porteDe = (p: string | null | undefined): number => (/^(mini|toy|peq)/i.test(p ?? '') ? -1 : /^(gra|gig)/i.test(p ?? '') ? 1 : 0);
