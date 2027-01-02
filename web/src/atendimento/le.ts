/** Lê a evolução por regras simples. Não decide nada: só aponta a frase e o que dá para adiantar. */
import { semAcento } from '../nucleo/texto';
import { citaRemedio, conhece, leFrase, naoLidos, NEGA, RELATO, TIRA, type Lida, type Lido, type NaoLido, type Prova } from '../receita/separa';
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
/** Lista do que a pessoa já toma não é receita nova. */
const TOMA = /\b(em uso|faz uso|usa|usava|toma|tomava|medicacao|medicacoes|medicamentos|remedios)\b/;
interface Acima { /** A última linha que termina em dois-pontos: "Suspender:" vale para a lista toda. */ cabeca: string; /** Dá para ler remédio sem verbo aqui. */ solto: boolean; /** Com partes escritas, exame sem verbo só é pedido na conduta. */ conduta: boolean }
/**
 * O que está acima da frase, no mesmo bloco. As frases vêm na ordem do texto, e cada pedaço dele é lido uma vez só:
 * reler o bloco a cada frase trava a digitação de quem escreve ou dita muito sem pular linha.
 */
function leAcima(t: string): (de: number) => Acima {
  const partes = partesDe(t);
  let lido = 0, linha = 0, cabeca = '', toma = false;
  return (de) => {
    const bloco = t.slice(lido, de).lastIndexOf('\n\n');
    if (bloco >= 0) {
      lido = linha = lido + bloco + 1;
      cabeca = '';
      toma = false;
    }
    const novo = t.slice(lido, de);
    toma ||= TOMA.test(semAcento(novo));
    // Só a linha que já acabou pode ser cabeça, e ela entra inteira, com as frases que vieram antes.
    const fim = /^[^]*[\n\r\u2028\u2029]/.exec(novo)?.[0].length;
    if (fim) {
      cabeca = [...semAcento(t.slice(linha, lido + fim)).matchAll(/^.*:[ \t]*$/gm)].pop()?.[0] ?? cabeca;
      linha = lido + fim;
    }
    lido = de;
    const conduta = !partes.length || partes.some((x) => x.k === 'conduta' && de >= x.corpo && de < x.fim);
    return { cabeca, conduta, solto: conduta && (partes.length > 0 || !toma) };
  };
}
/** "Prescrevo:", "Receita:", "Iniciar:": o que vem embaixo é para tomar. */
const MANDA = /\b(?:prescrev\w+|prescricao|receit\w+|inici(?:o|ar)|renov\w+|uso (?:oral|interno|externo|topico|ocular|nasal|inalatorio|injetavel))\b[^:]*:\s*$/;
/** Frase da consulta. O ponto de "1.000 mg" e o de "1 cp. de manhã" não acabam com ela, e a linha de baixo que só diz quanto tomar é do remédio de cima. */
const FRASE = /(?:[^.;!?\n]|(?<=\d)\.(?=\d)|(?<=\b(?:cp|cps|cpr|comp|caps|gts|amp))\.(?= )|(?<=[a-z]{4}[^\n:]*)\n(?=[ \t]*(?:(?:tomar|tome|usar|aplicar|pingar|inalar|dar)\s+)?(?:\d+(?:,\d+|\/\d)?|uma?|meio|meia|dois|duas) ?(?:cps?|cprs?|comp(?:rimidos?)?|caps?|c[aá]psulas?|gts?|gotas?|ml|jatos?|ampolas?|amp|aplica\S+|sach[eê]s?)\b))+/gi;
/** A frase seguinte ainda é do mesmo remédio: a outra etapa, o máximo, o cuidado de tomar. */
const CONTINUA = /^[\s•*-]*(?!\d{1,2} ?[.)º°-])(?:(?:e|ou)\s+)?(?:depois|apos|em seguida|a seguir|(?:n?os )?(?:outros|demais) dias|nas outras|se (?:nao melhor|pior|persist)\w*,? (?:dobrar|aumentar|reduzir|diminuir|repetir|tomar|usar|suspender|parar|interromper)|entao|max\w*|dose maxima|nao (?:passar|ultrapassar|exceder|tomar|usar|beber|dirigir|mastigar|partir|misturar|interromper|parar|suspender|aplicar)|pode repetir|repetir (?:em|apos|depois|a dose)|reduz\w*|aument\w*|diminu\w*|desmam\w*|tomar|tome|usar|aplicar|pingar|dissolver|diluir|agitar|em jejum|longe d|junto com|ate |se (?:dor|febre|necess|precis|enjoo|nausea|vomit|tosse|tiver)|(?:so|apenas|somente) se|por \d+ (?:dias|sem|mes)|total|quantidade|(?:\d|uma?\b|dois|duas|mei[oa]|1\/2))/;
/** O que já é outra decisão: a volta, o exame, o aviso para procurar ajuda. */
const SEPARA = /\b(?:volt\w+|retorn\w+|procur\w+|avis\w+|lig(?:ar|ue)|pronto|ps|upa|emergenc\w+|solicit\w+|exames?|hemograma|perfil|atestad\w+|encaminh\w+|agua por dia|litros?|esforco|fisio\w+|dieta|atividade|kg|semana que vem)\b/;
const SOBRE_TOMAR = /\d|\b(?:uma?|dois|duas|tres|mei[oa]|jejum|agua|comida|refeic\w+|noite|manha|almoco|jantar|dor|febre|necess\w+|precis\w+|alcool|dirigir|suspender|parar|interromper|mastigar|partir|rosto|olhos?|boca|max\w*|dobrar|dose)\b/;
/** As frases do texto, cada uma com os remédios que manda tomar. A marca na margem e o item da receita saem daqui, para nunca dizerem coisas diferentes. */
function* frases(t: string): Generator<{ de: number; cru: string; b: string; remedios: Lida; prova: Prova; fora: boolean; pede: boolean }> {
  const acima = leAcima(t), todas = [...t.matchAll(FRASE)];
  let segue = false;
  for (let k = 0; k < todas.length; k++) {
    const de = todas[k]!.index;
    let cru = todas[k]![0], b = semAcento(cru);
    const { cabeca, solto, conduta } = acima(de);
    // "Trouxe exames. Hemograma e TSH.": a frase seguinte ainda conta o que a pessoa trouxe.
    const pede = conduta && !JA_FEITO.test(cabeca.replace(/\b(?:pedi|solicita)\w*.*/, '')) && !(k > 0 && !/\n/.test(t.slice(todas[k - 1]!.index, de)) && /\b(?:tra[zg]|trouxe|result|exames?\b)/.test(semAcento(todas[k - 1]![0])));
    const fora = t[de + cru.length] === '?' || [TIRA, NEGA, RELATO].some((x) => x.test(cabeca));
    // Depois do ponto e vírgula, a lista que se estava ditando continua.
    const prova: Prova = MANDA.test(cabeca) || (segue && t[de - 1] === ';') ? 'sim' : solto ? 'dose' : 'nao';
    let remedios: Lida = fora ? { itens: [], duvida: [], manda: false } : leFrase(cru, prova, b);
    for (let mais; remedios.itens.length && (mais = todas[k + 1]); k++) {
      const c = semAcento(mais[0]), junta = t.slice(de, mais.index + mais[0].length);
      if (!CONTINUA.test(c) || SEPARA.test(c) || !SOBRE_TOMAR.test(c) || t[mais.index + mais[0].length] === '?' || /\n\s*\n/.test(junta)) break;
      const l = leFrase(junta, prova);
      // Só quando a frase de cima continua a mesma, com os mesmos remédios, e este pedaço fica com o último.
      if (l.itens.length !== remedios.itens.length || l.duvida.length !== remedios.duvida.length || l.itens.at(-1)!.ate < junta.trimEnd().length || citaRemedio(c)) break;
      [cru, b, remedios] = [junta, semAcento(junta), l];
    }
    segue = !fora && (remedios.manda || remedios.itens.length > 0 || (segue && t[de - 1] === ';'));
    yield { de, cru, b, remedios, prova, fora, pede };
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
/** O que o texto manda tomar, um por um, o que ficou em dúvida e o que parece remédio e não foi lido. `dito` é o pedaço do remédio, e `trecho`, a frase inteira em que ele está. */
export function leRemedios(t: string): { itens: (Lido & { dito: string; trecho: string })[]; duvida: string[]; naoLi: NaoLido[] } {
  const l = [...frases(t.normalize('NFC'))];
  return { itens: l.flatMap((x) => x.remedios.itens.map((i) => ({ ...i, dito: seu(x.cru, i), trecho: x.cru.trim() }))), duvida: l.flatMap((x) => x.remedios.duvida), naoLi: l.flatMap((x) => (x.fora ? [] : naoLidos(x.cru, x.remedios, x.prova, x.b))) };
}
const seu = (cru: string, x: Lido): string => cru.slice(x.de, x.ate).replace(/^[\s,]+|[\s,;+]+$/g, '');
/** A parte da frase que é de cada remédio, como foi escrita. */
export const remediosDitos = (t: string): string[] => [...frases(t.normalize('NFC'))].flatMap(({ cru, remedios }) => remedios.itens.map((x) => seu(cru, x)));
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
  for (const { de: inicio, cru, b, remedios, fora, pede } of frases(t)) {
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
    for (const x of remedios.itens) poe({ index: x.ini, 0: x.nome.length > x.fim - x.ini ? cru.slice(x.ini, x.fim) : x.nome }, { tipo: 'receita', titulo: 'Abrir a receita', texto: alta(x.nome) });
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
