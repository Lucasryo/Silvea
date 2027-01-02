/** Lê a evolução por regras simples. Não decide nada: só aponta a frase e o que dá para adiantar. */
import { semAcento } from '../nucleo/texto';
import { sobrou } from '../receita/cobre';
import { corta, type Corte, type Fora, type Leitura, type Pergunta, type Porque } from '../receita/corta';
import { conhece, listas, NEGA, RELATO, TIRA } from '../receita/separa';
import { partesDe, type Achado } from './evolucao';
import { JA_FEITO, SO_PEDIDO } from './pedido';

export { prontos } from '../receita/separa';

const N: Record<string, number> = {
  um: 1, uma: 1, dois: 2, duas: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, dez: 10, quinze: 15, vinte: 20, trinta: 30, sessenta: 60, noventa: 90,
};
const NUM = `(\\d{1,3}|${Object.keys(N).join('|')})`;
const LUGARES: [RegExp, string, boolean][] = [
  [/\bjoelhos?\b/, 'joelho', true], [/\bombros?\b/, 'ombro', true], [/\bquadril\b/, 'quadril', true], [/\bcoxas?\b/, 'coxa', true],
  [/\bpanturrilhas?\b/, 'panturrilha', true], [/\btornozelos?\b/, 'tornozelo', true], [/\bcotovelos?\b/, 'cotovelo', true], [/\bpunhos?\b/, 'punho', true],
  [/\blombar\b/, 'lombar', true], [/\b(nuca|pescoco)\b/, 'nuca', false], [/\bpeito\b/, 'peito', true], [/\b(barriga|abdome)\b/, 'barriga', false], [/\bvirilha\b/, 'virilha', true],
];
/** "Pedir ao marido que venha junto" e "pedir para ligar" são recado, não exame. */
const NAO_E_EXAME = /^(que|retorno|atestado|avaliacao|parecer|encaminhamento|desculpa|ajuda|para|pra|ao|aos)\b|\bque\b/;
/** "Solicito ressonância, e retorno em 90 dias": a lista de exames acaba onde começa a outra decisão. */
const OUTRA_DECISAO = /(?:\s*[,+]\s*(?:e\s+)?|\s+e\s+)(?=(?:retorno|retornar|rto|reavali\w+|revejo|rever|voltar|atestado|afast\w+|encaminh\w+|prescrev\w+|receit\w+|renov\w+|inici\w+|orient\w+|manter|mantenho|suspend\w+)\b)/;
/** "Se piorar, solicitar tomografia" e "talvez pedir ressonância" ainda não são pedido. */
const DUVIDA = /\b(se|caso|talvez|pens\w+|cogit\w+|consider\w+|discut\w+)\b/;
interface Acima { /** A última linha que termina em dois-pontos: "Suspender:" vale para a lista toda. */ cabeca: string; /** Com partes escritas, exame sem verbo só é pedido na conduta. */ conduta: boolean }
/**
 * O que está acima da frase, no mesmo bloco. As frases vêm na ordem do texto, e cada pedaço dele é lido uma vez só:
 * reler o bloco a cada frase trava a digitação de quem escreve ou dita muito sem pular linha.
 */
function leAcima(t: string): (de: number) => Acima {
  const partes = partesDe(t);
  let lido = 0, linha = 0, cabeca = '';
  return (de) => {
    const bloco = t.slice(lido, de).lastIndexOf('\n\n');
    if (bloco >= 0) {
      lido = linha = lido + bloco + 1;
      cabeca = '';
    }
    const novo = t.slice(lido, de);
    // Só a linha que já acabou pode ser cabeça, e ela entra inteira, com as frases que vieram antes.
    const fim = /^[^]*[\n\r\u2028\u2029]/.exec(novo)?.[0].length;
    if (fim) {
      cabeca = [...semAcento(t.slice(linha, lido + fim)).matchAll(/^.*:[ \t]*$/gm)].pop()?.[0] ?? cabeca;
      linha = lido + fim;
    }
    lido = de;
    const conduta = !partes.length || partes.some((x) => x.k === 'conduta' && de >= x.corpo && de < x.fim);
    return { cabeca, conduta };
  };
}
/** Frase da consulta. O ponto de "1.000 mg" e o de "1 cp. de manhã" não acabam com ela. */
const FRASE = /(?:[^.;!?\n]|(?<=\d)\.(?=\d)|(?<=\b(?:cp|cps|cpr|comp|caps|gts|amp))\.(?= ))+/gi;
/** As frases do texto, para o que não é remédio. Remédio quem acha é `corta`, no texto inteiro. */
function* frases(t: string): Generator<{ de: number; cru: string; b: string; fora: boolean; pede: boolean }> {
  const acima = leAcima(t), todas = [...t.matchAll(FRASE)];
  for (let k = 0; k < todas.length; k++) {
    const de = todas[k]!.index, cru = todas[k]![0], { cabeca, conduta } = acima(de);
    // "Trouxe exames. Hemograma e TSH.": a frase seguinte ainda conta o que a pessoa trouxe.
    const pede = conduta && !JA_FEITO.test(cabeca.replace(/\b(?:pedi|solicita)\w*.*/, '')) && !(k > 0 && !/\n/.test(t.slice(todas[k - 1]!.index, de)) && /\b(?:tra[zg]|trouxe|result|exames?\b)/.test(semAcento(todas[k - 1]![0])));
    yield { de, cru, b: semAcento(cru), fora: t[de + cru.length] === '?' || [TIRA, NEGA, RELATO].some((x) => x.test(cabeca)), pede };
  }
}
/** O que dá alergia e não está no catálogo de remédios. Lista curta, só para separar os nomes de uma frase; pede leitura de profissional. */
const DA_ALERGIA = /^(?:penicilinas?|sulfas?|cefalosporinas?|latex|iodo|contraste|corantes?|aas|aines?|camarao|amendoim|leite|ovo|soja|trigo|mel|abelha|polen|acaros?|mofo|niquel|esparadrapo|anti-?inflamatorios?)$/;
const ALERGIA = /\b(?:(?:alergias?|alergic[oa]s?|hipersensibilidade|hipersensivel)\s*(?::\s*|(?:a|ao|aos|as|com)\s+)|reac(?:ao|oes)(?: alergicas?)?\s+(?:a|ao|aos|as|com)\s+)(?:(?:a|ao|aos|as|o|os)\s+)?([a-z][a-z-]{2,}(?:\s+[a-z]{4,})?)/g;
/** Onde o nome acaba: o que vem depois conta a história, e não a substância. */
const CAUDA = /\s+(?:desde|quando|com|e|na|no|em|que|ja|nao|por|pela|pelo|grave|leve|severa|moderad[oa]|importante|conhecid[oa]|confirmad[oa]|refer\w+|relat\w+|prescrev\w+|receit\w+|inici\w+|nega\w*|usa|toma|hoje|segundo|conforme)(?:\s.*)?$/;
const NAO_E_NOME = /^(?:confirmar|esclarecer|investigar|nega\w*|nao|nenhuma?|sem|nada|medicament\w*|remedios?|aliment\w*|desconhec\w+|ausente|ninguem|qualquer|algum\w*|outr[oa]s?)\b/;
/** "Mãe com alergia a", "alergia a dipirona na família": é da família. "Mãe refere alergia a" conta a de quem está ali, e "filha alérgica" pode ser ela. A mesma regra de `relido.rs`. */
const PARENTE = '(?:mae|pais?|irma(?:os?|s)?|avos?|ti[oa]|prim[oa]|marido|espos[oa]|famili(?:a|ar|ares)|parentes?)';
const DA_FAMILIA = new RegExp(`\\b${PARENTE}(?:\\s+(?!(?:refere|relata|informa|diz|conta|contou|traz|trouxe|lembra|acha)\\b)\\S+){0,3}\\s*$`);
const NA_FAMILIA = new RegExp(`^\\s+(?:na|da|do|no)\\s+(?:\\S+\\s+)?${PARENTE}\\b`);
/** As alergias que uma frase diz que a pessoa tem, com o lugar de cada nome. A negação vale no pedaço dela: "nega outras alergias" não apaga a primeira. */
function alergiasDaFrase(cru: string, b: string): { de: number; ate: number; ini: number; nome: string }[] {
  const r: { de: number; ate: number; ini: number; nome: string }[] = [];
  for (const m of b.matchAll(ALERGIA)) {
    const antes = b.slice(0, m.index).split(/[,;]|\b(?:mas|porem)\b/).at(-1)!;
    if (NEGA.test(antes) || DA_FAMILIA.test(antes) || NAO_E_NOME.test(m[1]!)) continue;
    let ini = m.index + m[0].length - m[1]!.length, nome = m[1]!.replace(CAUDA, '');
    const um = nome.split(/\s/)[0]!;
    if (um !== nome && !conhece(nome) && (conhece(um) || DA_ALERGIA.test(um))) nome = um;
    if (NA_FAMILIA.test(b.slice(ini + nome.length))) continue;
    r.push({ de: m.index, ate: ini + nome.length, ini, nome: cru.slice(ini, ini + nome.length) });
    // "Penicilina, dipirona e látex": os outros só quando são nome conhecido.
    for (const mais = /(?:\s*[,/+]\s*|\s+(?:e|ou)\s+)(?:(?:e|a|ao|aos|as|o|os)\s+)*([a-z][a-z-]{2,})/y; ; ) {
      mais.lastIndex = ini + nome.length;
      const q = mais.exec(b);
      if (!q || !(conhece(q[1]!) || DA_ALERGIA.test(q[1]!))) break;
      nome = q[1]!;
      ini = mais.lastIndex - nome.length;
      r.push({ de: ini, ate: ini + nome.length, ini, nome: cru.slice(ini, ini + nome.length) });
    }
  }
  return r;
}
const naFicha = (nome: string, ficha: string[]): boolean => ficha.some((q) => semAcento(q).includes(semAcento(nome)) || semAcento(nome).includes(semAcento(q)));
/** "Nega alergias", "sem alergia", "alergias: nenhuma". "Nega alergia a dipirona" fala só dela. */
const NEGA_TODAS = /\b(?:nega|negou|sem|nao (?:tem|refere|relata|apresenta|ha|possui))\s+(?:(?:qualquer|historic[oa]|historia|antecedentes?|ter|de|outras?)\s+)*alergias?\b(?!\s+(?:a|ao|aos|as)\s)|\balergias?\s*:?\s+(?:nega|nao|nenhuma|negativ\w+|ausentes?)\b|\bnao (?:e|era) alergic[oa]\b(?!\s+(?:a|ao|aos|as)\s)|\bnkda\b/;
/** O que o texto diz de alergia e a ficha ainda não tem. `nega`: diz que não há nenhuma. Quem registra é a pessoa. */
export function alergiasDitas(t: string, ficha: string[] = []): { tem: string[]; nega: boolean } {
  const tem: string[] = [];
  let nega = false, disse = false;
  for (const { 0: cru } of t.normalize('NFC').matchAll(/[^.;!?\n]+/g)) {
    const b = semAcento(cru);
    if (b.length !== cru.length) continue;
    for (const x of alergiasDaFrase(cru, b)) {
      disse = true;
      if (!naFicha(x.nome, [...ficha, ...tem])) tem.push(alta(x.nome));
    }
    nega ||= NEGA_TODAS.test(b);
  }
  return { tem, nega: nega && !disse };
}
/** O que o texto diz de remédio e a pessoa ainda precisa responder. `leituras`: as que cabem, para escolher com um toque. */
export interface NaoLi { trecho: string; nome: string; como: string; frase: string; porque: Porque; leituras: Leitura[]; itens: Corte[] }
export interface DoTextoLido { itens: (Corte & { dito: string })[]; naoLi: NaoLi[]; /** O que o texto diz de remédio e não é para tomar agora, com o motivo. */ fora: Fora[] }
/** A mesma conta serve à margem, à receita e ao lote: guarda a última, que é quase sempre a mesma. */
let ultimo: { t: string; n: unknown; l: DoTextoLido } | null = null;
const limpa = (t: string): string => t.replace(/\s+/g, ' ').trim();
/** Onde o nome acaba numa linha que ninguém entendeu: antes do primeiro número. */
const parte = (t: string): { nome: string; como: string } => {
  const x = limpa(t).replace(/^(?:[-•*]|\d{1,2}[.)])\s*/, ''), m = /^(\S+(?: \S+){0,3}?(?: \d[\d.,]*(?:\/[\d.,]+)? ?(?:mg|mcg|g|ui|%)(?:\/ml)?)?)[ ,:-]+(?=\d|mei[oa]|uma? |se |à |ao |de |em )(.+)$/i.exec(x);
  return m ? { nome: m[1]!, como: m[2]! } : { nome: x, como: '' };
};
/** A linha como foi escrita, para ir assim ao papel: o primeiro nome, e tudo o que vem com ele. */
function inteira(t: string, x: Pergunta): { nome: string; como: string } {
  const [i] = x.itens;
  if (!i) return parte(x.trecho);
  if (x.itens.length === 1) return { nome: i.nome, como: i.como };
  const antes = i.leva.filter((l) => l.ate <= i.ini).map((l) => limpa(t.slice(l.de, l.ate)));
  return { nome: i.nome, como: [...antes, limpa(t.slice(i.fim, x.ate)).replace(/^[\s,;:.-]+/, '')].filter(Boolean).join(', ') };
}
/**
 * O que o texto manda tomar, um por um, o que precisa de resposta e o que não é para tomar. Do começo de um remédio até o
 * começo do outro é tudo dele. `dito` e `trecho` são esse pedaço, como foi escrito. Nada some: `sobrou` confere a conta.
 */
export function leRemedios(cru: string): DoTextoLido {
  const t = cru, n = listas();
  if (ultimo?.t === t && ultimo.n === n.versao) return ultimo.l;
  const c = corta(t, n), presos = new Set(c.perguntas.flatMap((x) => x.itens.map((y) => y.ini)));
  const itens = c.itens.filter((x) => !presos.has(x.ini)).map((x) => ({ ...x, dito: limpa(x.trecho) }));
  const naoLi: NaoLi[] = c.perguntas.map((x) => ({ trecho: limpa(x.trecho), frase: x.trecho, porque: x.porque, leituras: x.leituras, itens: x.itens, ...inteira(t, x) }));
  for (const s of sobrou(t, { itens, vistos: [...c.fora, ...c.perguntas].map((x) => x.trecho) })) naoLi.push({ trecho: s.trecho, frase: s.trecho, porque: 'nao_sei', leituras: [], itens: [], ...parte(s.trecho) });
  const l = { itens, naoLi, fora: c.fora };
  ultimo = { t, n: n.versao, l };
  return l;
}
/** O pedaço de cada remédio, como foi escrito. */
export const remediosDitos = (t: string): string[] => leRemedios(t).itens.map((x) => x.dito);
const alta = (t: string): string => (t ? t[0]!.toUpperCase() + t.slice(1) : t);
/** "Hemograma e TSH", "Mantenho a dieta, colher lipidograma": o pedido sem "solicito", quando o trecho inteiro é só ele. */
function semVerbo(b: string): RegExpExecArray | null {
  for (const s of b.matchAll(/^[\s•*-]*(?:\d{1,2}[.)] ?)?(?:(?:conduta|cd|plano|pedidos?)\s*:\s*)?|[,;+]\s*(?:e\s+)?|\s+(?:e|com)\s+/g)) {
    SO_PEDIDO.lastIndex = s.index + s[0].length;
    const antes = b.slice(0, s.index), m = (!/com\s+$/.test(s[0]) || /\b(?:retorn|volt)\w*/.test(antes)) && !JA_FEITO.test(antes) ? SO_PEDIDO.exec(b) : null;
    if (m) return Object.assign(m, { 0: m[0].slice(0, m[0].lastIndexOf(m[1]!) + m[1]!.length), 2: m[1]! });
  }
  return null;
}
const numero = (t: string): number => N[t] ?? Number(t);

/**
 * Pula frase negada e relato do passado: "nega dor no joelho" e "trouxe exame" não viram pedido.
 * `marcadas` são as regiões que já estão no corpo; `alergias`, as que a ficha já tem.
 */
export function entende(t: string, marcadas: string[] = [], alergias: string[] = []): Achado[] {
  const r: Achado[] = [];
  for (const x of leRemedios(t).itens) {
    const chave = `receita:${semAcento(x.nome)}`;
    if (!r.some((q) => q.chave === chave)) r.push({ tipo: 'receita', titulo: 'Abrir a receita', texto: alta(x.nome), de: x.ini, ate: x.fim, chave });
  }
  for (const { de: inicio, cru, b, fora, pede } of frases(t)) {
    // Letra com acento solto muda o tamanho e tiraria o sublinhado do lugar.
    if (b.length !== cru.length) continue;
    const poe = (m: { index: number; 0: string }, a: Omit<Achado, 'chave' | 'de' | 'ate'>): void => {
      const de = inicio + m.index;
      const x: Achado = { ...a, de, ate: de + m[0].trimEnd().length, chave: `${a.tipo}:${semAcento(a.texto)}` };
      if (!r.some((q) => q.chave === x.chave)) r.push(x);
    };
    const nega = NEGA.test(b);
    let m: RegExpExecArray | null;
    for (const x of alergiasDaFrase(cru, b)) if (!naFicha(x.nome, alergias)) poe({ index: x.de, 0: cru.slice(x.de, x.ate) }, { tipo: 'alergia', titulo: 'Registrar alergia', texto: alta(x.nome) });
    if (!nega && !RELATO.test(b)) {
      if ((m = /\b(solicito|solicitar|solicitado|solicitados|peco|pedir|requisito|requisitar)\s+(.+)$/.exec(b) ?? (pede && !fora ? semVerbo(b) : null)) && !DUVIDA.test(b.slice(0, m.index))) {
        const ini = m.index + m[0].length - m[2]!.length;
        const acaba = OUTRA_DECISAO.exec(m[2]!)?.index ?? m[2]!.length;
        m[0] = m[0].slice(0, m[0].length - m[2]!.length + acaba);
        m[2] = m[2]!.slice(0, acaba);
        const itens: string[] = [];
        let p = 0;
        for (const q of m[2]!.split(/(\s*,\s*|\s*\+\s*|\s+e\s+(?!(?:perfil(?! lip)|fracoes|vias)\b))/)) {
          if (!/^(\s*,\s*|\s*\+\s*|\s+e\s+)$/.test(q)) {
            const c = /^(?:(?:os|as|o|a|um|uma|novo|nova|exames?(?: de)?)\s+)*(.*?)(?:\s+(?:para|pois|porque|com(?! contraste)|em(?! jejum)|antes|ate)\b.*)?$/.exec(q)?.[1] ?? '';
            if (c.length > 2 && !NAO_E_EXAME.test(c)) {
              const i = ini + p + q.indexOf(c);
              itens.push(alta(cru.slice(i, i + c.length)));
            }
          }
          p += q.length;
        }
        if (itens.length) poe(m, { tipo: 'exame', titulo: 'Pedir exame', texto: itens.join(', ') });
      }
      if ((m = /\b(?:encaminho|encaminhar|encaminhado|encaminhada)\b.*?\b(?:ao|para o|para a|para|a)\s+([^\s,][^,]*)/.exec(b))) {
        const i = m.index + m[0].length - m[1]!.length;
        poe(m, { tipo: 'encaminha', titulo: 'Encaminhar', texto: alta(cru.slice(i, i + m[1]!.length).trim()) });
      }
      if ((m = new RegExp(`\\b(?:atestado|afastamento|afasto)\\b[^\\d]*?\\b${NUM}\\s+dias?`).exec(b))) {
        const n = numero(m[1]!);
        poe(m, { tipo: 'atestado', titulo: 'Fazer atestado', texto: `De ${n} ${n === 1 ? 'dia' : 'dias'}`, dias: n });
      }
      if ((m = new RegExp(`\\b(?:(?:retorno|retornar|reavaliar|reavalio|reavaliacao|volta|voltar|revejo|rever)\\b.*?\\b(?:em|daqui a)|(?:retorno|rto)\\s*:?)\\s+${NUM}\\s+(dias?|semanas?|mes|meses)`).exec(b))) {
        const n = numero(m[1]!) * (m[2]!.startsWith('sem') ? 7 : m[2]!.startsWith('mes') ? 30 : 1);
        if (n > 0 && n < 400) poe(m, { tipo: 'retorno', titulo: 'Retorno', texto: `Em ${n} ${n === 1 ? 'dia' : 'dias'}`, dias: n });
      }
    }
    if (!nega && /\b(dor|dores|doi|doendo|dolorid[oa])\b/.test(b)) {
      for (const [re, regiao, temLado] of LUGARES) {
        const q = re.exec(b);
        if (!q || marcadas.some((x) => semAcento(x).includes(regiao))) continue;
        const e = /\besquerd/.test(b);
        const lado = !temLado || e === /\bdireit/.test(b) ? null : e ? 'esquerdo' : 'direito';
        poe(q, { tipo: 'corpo', titulo: 'Marcar no corpo', texto: lado ? `${alta(regiao)}, lado ${lado}` : temLado ? `${alta(regiao)}, escolha o lado` : alta(regiao), regiao, lado, semLado: temLado && !lado });
      }
    }
  }
  return r.sort((a, b) => a.de - b.de).filter((x, i, v) => !i || x.de >= v[i - 1]!.ate);
}
