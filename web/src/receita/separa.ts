import { semAcento } from '../nucleo/texto';

/**
 * Quais remédios uma frase manda tomar, e o que é de cada um. É a única leitura de remédio do sistema: servem-se dela a
 * margem da consulta, a receita e o Assistente. Por regras, a mesma frase dá sempre a mesma resposta. Nunca completa nem
 * sugere dose: o que a frase não diz fica vazio, e o que ela deixa em dúvida volta em `duvida`, para a pessoa decidir.
 */
export interface Lido {
  nome: string;
  como: string;
  /** Onde o nome está na frase: é o que a consulta sublinha. */
  ini: number;
  fim: number;
  /** O pedaço da frase que é deste remédio. */
  de: number;
  ate: number;
}
export interface Lida { itens: Lido[]; /** Nomes ditos sem ficar claro se entram na receita. */ duvida: string[]; /** A frase manda tomar alguma coisa: a lista que vem depois do ponto e vírgula continua valendo. */ manda: boolean }
/** Quanto a frase já prova sozinha. `dose`: sem verbo, pede tamanho e jeito de tomar. `sim`: está numa lista de receita. `ordem`: alguém pediu uma receita. */
export type Prova = 'nao' | 'dose' | 'sim' | 'ordem';

/* ---------- os nomes conhecidos ---------- */
let sabidos = new Set<string>(), juntos = new Set<string>(), nunca = new Set<string>();
const chave = (v: string[]): string => [...v].sort().join('+');
export function aprende(um: string, dois: string, nuncaSo: string): void {
  sabidos = new Set(um.split(','));
  juntos = new Set(dois.split(',').map((x) => chave(x.split('+'))));
  nunca = new Set(nuncaSo.split(','));
}
/** Os nomes descem depois da tela. Sem eles, o que tem dose escrita ainda separa. */
export async function prontos(deNovo = false): Promise<void> {
  if (sabidos.size > 1 && !deNovo) return;
  const n = await import('./nomes');
  aprende(n.UM, n.DOIS, n.NUNCA_SO);
}
/** Também estão na comida e no exame: só são remédio com o tamanho escrito. */
const NA_COMIDA = /^(?:ureia|zinco|calcio|ferro|potassio|sodio|cafeina|magnesio|glicose|soro fisiologico)$/;

/* ---------- as palavras ---------- */
/** O que segue o remédio e diz quanto: "1 comprimido", "20 gotas". */
export const DOSE = 'comprimidos?|cps?|cpr|comp|capsulas?|caps|gotas?|gts|ml|jatos?|ampolas?|saches?|colher(?:es)?|adesivos?|puffs?|unidades?|aplicac(?:ao|oes)|doses?|supositorios?';
const N = '\\d+(?:[.,]\\d+)*';
const UM_TAM = `${N} ?(?:mg|mcg|ug|g|ui|%|meq)(?![a-z])(?: ?\\/ ?(?:${N})? ?(?:ml|g|dose|gota|jato)(?![a-z]))?`;
const TAM = new RegExp(`\\s+(?:de )?(?:${N} ?[/+] ?)?${UM_TAM}(?: ?[/+] ?${UM_TAM})?`, 'y');
const SEM_UNIDADE = new RegExp(`\\s+\\d{2,}(?:[.,]\\d+)*(?![\\d.,]*\\d| ?(?:\\/|em\\b|x\\b|vez|a cada|dias?\\b|semanas?\\b|mes|h\\b|hs\\b|horas?\\b|(?:${DOSE})\\b))`, 'y');
const QTD = new RegExp(`(?:(\\d+(?:,\\d+)?|um|uma|dois|duas|tres|meio|meia) ?(?:${DOSE})|${UM_TAM}) de `, 'y');
const SAL = /(?:(?:di)?cloridrato|bromidrato|maleato|besilato|succinato|tartarato|hemitartarato|fosfato|sulfato|acetato|propionato|dipropionato|furoato|valerato|nitrato|mesilato|fumarato|hemifumarato|citrato|oxalato|decanoato|enantato) d[eo] /y;
const QUALI = /(?:\s+(?:sodic[oa]|potassic[oa]|calcic[oa]|magnesic[oa]|dissodic[oa]|monoidratad[oa]|tri-?hidratad[oa]|retard|xr|sr|lp|od|cr|er|la|mups|flash|duo|plus|forte|infantil|pediatric[oa]|gotas|xarope|creme|pomada|gel|spray|colirio|solucao|suspensao|injetavel|sublingual|efervescente|nph|regular|lispro|degludeca|nasal)\b(?! por\b))+/y;
/** Jeito de tomar logo depois do nome: prova que a palavra de antes é um remédio, mesmo fora da lista. */
const COMO = new RegExp(`\\s*,?\\s+(?:(?:${N}|um|uma|dois|duas|meio|meia) ?(?:${DOSE})\\b|(?:de )?\\d+ ?(?:\\/|em|h\\/) ?\\d+ ?h?)`, 'y');
/** Palavra de tempo, de comida, de medida e de ligação: nunca é o começo de um remédio. */
const VAZIA = /^(?:renov\w*|prescrev\w*|receit\w*|inici\w*|associ\w*|acrescent\w*|para|pela|pelo|pelos|pelas|hoje|amanha|ontem|agora|entao|depois|antes|durante|quando|caso|cada|todo|todos|toda|todas|dia|dias|diari\w*|semana\w*|mes|meses|hora|horas|noite|noites|manha|manhas|tarde|tardes|cafe|almoco|jantar|lanche|jejum|deitar|dormir|acordar|segunda|terca|quarta|quinta|sexta|sabado|domingo|feira|janeiro|fevereiro|marco|abril|maio|junho|julho|agosto|setembro|outubro|novembro|dezembro|agua|leite|suco|soro|comida|refeic\w+|aliment\w+|comprimid\w*|capsul\w*|gota\w*|sache\w*|ampola\w*|jato\w*|colher\w*|adesivo\w*|unidade\w*|dose\w*|caixa\w*|frasco\w*|total\w*|maxim\w+|minim\w+|inicial\w*|final|seguid\w*|intervalo\w*|pausa|uso|usar|tomar|tome|passar|aplicar|pingar|inalar|dissolver|diluir|completar|aument\w+|reduz\w*|diminu\w+|mante\w*|continu\w*|troc\w+|suspen\w*|evit\w*|parar|depend\w+|conforme|sempre|ainda|tambem|apenas|somente|outro|outra|outros|outras|mais|menos|meio|meia|metade|dois|duas|tres|quatro|cinco|seis|sete|oito|nove|melhora\w*|piora\w*|dor|dores|febre|tosse|enjoo|nausea\w*|peso|glicose|glicemia|pressao|temperatura|paciente|retorno|exame\w*|hemograma|favor|conduta|receita|ordem|nega|refere|relata|queixa|boca|olho|olhos|nariz|narina|pele|local|lado|direito|esquerdo|contínuo|continuo|via|oral|sintoma\w*|necessario|precisar|ele|ela|seu|sua|este|esta|esse|essa|isso|sem|com|por|que|nao|nem|bem|boa|bom)$/;
/** Cuidado que se inicia ou se prescreve e não é remédio. */
const CUIDADO = /^(?:fisio|psico|fono|terap|exercic|ativid|caminh|along|repous|dieta|hidrat|gelo|compress|curativ|banho|acompanh|tratam|desmam|investig|reabilit|oculos|lente|palmilha|atestad|pedido|orienta|medicac|medicam|remedio|cuidad|higien|massag|sessao|sessoes|perda|control|monitor|observ|afastam|descanso|protetor|vacina|cessa|sono|musculac|natac|pilates|yoga)/;

/* ---------- a decisão ---------- */
export const NEGA = /\b(nao|sem|nem|nega|negou|nenhum|nenhuma|dispenso|suspendo|cancelo|recusa|recusou|evitar)\b/;
export const RELATO = /\b(veio|trouxe|teve|recebeu|fez|ultimo|ultima|anterior|ja tem|pede|pediu|quer|perguntou|usava|tomava)\b/;
/** O que tira o remédio da receita, dito antes ou depois dele. */
export const TIRA = /\b(nao|nunca|jamais|evit\w*|suspen\w+|cancel\w+|recus\w+|interromp\w+|parar|paro|parou|retir\w+|deix\w+ de|contraindic\w+|dispens\w+)\b/;
/** Ainda não é decisão: quem atende só está pensando, ou depende de outra coisa. */
const TALVEZ = /\b(se|caso(?! (?:de|clinico)\b)|quando|talvez|consider\w+|avali\w+|discut\w+|pens\w+|cogit\w+|possibilidade|orientad[oa] a)\b/;
/** "Não passar de 4 por dia" e "evitar sol" são jeito de tomar, não recusa do remédio. */
const JEITO_DE_TOMAR = /\b(?:nao|nunca|evitar|sem)\s+(?:(?:passar|ultrapassar|exceder|mastigar|partir|abrir|dirigir|beber|pular|misturar|suspender|interromper|parar|repetir|engolir)\b|(?:tomar|usar)\s+(?:com|junto|em jejum|antes|depois|mais (?:de|que))\b|(?:o |a )?(?:sol|alcool|bebida\w*|leite|jejum|exposicao|acucar)\b)|\b(?:se|caso|quando) nao \w+|\b(?:suspender|parar|interromper) (?:se|caso|em caso)\b/g;
const PARAR = /\b(?:suspen\w+|paro|parar|retir\w+|interromp\w+|cancel\w+|substitu\w+|troc\w+)\b/g;
/** Fala de um remédio que não entra nesta receita: parado, trocado, mantido, em uso ou só se algo acontecer. */
const FICA_FORA = /(?:(?:eu|vou|ja|tambem|por ora|ela|ele|paciente)\s+)*(?:nao|nem|nunca|sem|evit\w*|suspen\w+|cancel\w+|interromp\w+|par(?:ar|o|e|ou)|retir\w+|dispens\w+|contraindic\w+|troc\w+|substitu\w+|mant(?:er|enho|em|ido|ida)|segue|segu(?:ir|e) com|continu\w+|usa|usava|toma|tomava|em uso|faz uso|se|caso|quando)\b/y;
/** O jeito de tomar acaba onde começa o pedido de exame, o retorno ou o papel: a folha que a pessoa leva não diz "solicito hemograma". */
const OUTRA_DECISAO = /(?:solicit\w+|peco|requisit\w+|retorno|retornar|rto|reavali\w+|revejo|encaminh\w+|atestado|afast\w+|oriento)\b/y;
const VERBO = /\b(?:renovo|renovar|prescrevo|prescrever|receito|receitar|inicio|iniciar|associo|associar|acrescento|acrescentar)\b\s*:?\s*(?:(?:o|a|os|as|uso de|um|uma|tambem|hoje|agora|entao)\b\s*)*/g;
/** Tudo se inicia, até dor: com esse verbo, só com dose, forma ou hora de tomar. */
const DE_REMEDIO = /\d\s*(?:mg|mcg|ui|ml|g)\b|\b(?:comprimid|capsul|gota|jato|sache|ampola|dragea|pomada|colirio)|\d+ em \d+ h|\d+\/\d+ ?h/;
const JEITO = /\d+ em \d+ (?:horas|h\b)|\d+\/\d+ ?h|\d+ ?x ?(?:ao|por|\/)? ?dia|vez(?:es)? (?:ao|por) dia|de manha|pela manha|a noite|ao deitar|por \d+ (?:dias|semanas|meses)|comprimido|\bcps?\b|capsula|gotas|se dor|se febre/;
/** Com hora ou prazo, alguém quis que fosse tomado: fora do lugar, vira dúvida, e não silêncio. */
const QUER_TOMAR = /\d+ em \d+ ?h|\d+\/\d+ ?h?\b|vez(?:es)? (?:ao|por) dia|\d ?x ?(?:ao|por|\/)? ?dia|por \d+ (?:dias|semanas|meses)/;
const ROTULO = /^(?:\s*(?:[-\u2013•*·]|\d{1,2} ?[.)º°-](?!\d)))?\s*(?:(?:conduta|cd|receita|prescricao|rp)\s*:\s*)?(?:[-\u2013•*·]\s*)?/;
const LIGA = /\s*(?:[,;|\n]|\+|\be\b|\bmais\b(?! (?:de|que|ou)\b)|\bassociad[oa]s? (?:a|ao|com)\b|\bjunto (?:com|a|ao)\b|\balem d[aeo]\b|\bcom\b|\bpor\b)[\s,|]*(?:(?:e|mais|tambem|ainda|entao|o|a|os|as|um|uma|uso de)\b[\s,|]*)*/g;
const LIGA_NOMES = /\s*(\+|\/|\bcom\b|\be\b|\bassociad[oa]s? (?:a|ao|com)\b)\s*/y;

/** Procura a partir de `p`, e não adiante. */
function em(r: RegExp, b: string, p: number): RegExpExecArray | null {
  r.lastIndex = p;
  return r.exec(b);
}
/** O nome mais comprido da lista que começa aqui: "ácido acetilsalicílico" antes de "ácido". Devolve onde ele acaba. */
function sabido(b: string, p: number): number {
  let fim = 0;
  const palavra = /[a-z][a-z0-9-]*/y;
  for (let n = 0, q = p; n < 6; n++) {
    const m = em(palavra, b, q);
    if (!m) break;
    q += m[0].length;
    if (sabidos.has(b.slice(p, q).replace(/\s+/g, ' '))) fim = q;
    const e = em(/[ \t]+/y, b, q);
    if (!e) break;
    q += e[0].length;
  }
  return fim;
}
interface Nome { ini: number; fim: number; /** Está na lista. */ sabe: boolean; /** Traz o tamanho: "500 mg". */ tam: boolean; /** O que foi dito antes do nome: "1 comprimido de". */ qtd: string; mgAntes: string; de: number }
/** O remédio que começa em `p`. `livre` aceita palavra sem dose nenhuma, porque o verbo de antes já disse o que ela é. */
function nomeEm(b: string, p: number, livre: boolean): Nome | null {
  const de = p, q = em(QTD, b, p);
  if (q) p += q[0].length;
  const qtd = q?.[1] ? q[0].slice(0, -4) : '', mgAntes = q && !q[1] ? q[0].slice(0, -4) : '';
  const sal = em(SAL, b, p);
  let dele = p + (sal?.[0].length ?? 0), fim = sabido(b, dele);
  if (!fim && sal) fim = sabido(b, (dele = p));
  const sabe = fim > 0;
  const soma = (r: RegExp): boolean => { const m = em(r, b, fim); if (m) fim += m[0].length; return Boolean(m); };
  const tamanho = (): boolean => {
    // "Insulina 10 UI antes do café": ali a UI é quanto aplicar, e não o tamanho.
    const m = em(TAM, b, fim);
    if (!m || (/^insulina/.test(b.slice(dele, fim)) && /\bui$/.test(m[0]))) return false;
    fim += m[0].length;
    return true;
  };
  let tam = false;
  if (sabe) {
    const partes = [b.slice(dele, fim).replace(/\s+/g, ' ')];
    soma(QUALI);
    tam = tamanho();
    for (;;) {
      const l = em(LIGA_NOMES, b, fim);
      if (!l) break;
      const i = fim + l[0].length, sal2 = em(SAL, b, i), i2 = i + (sal2?.[0].length ?? 0), f2 = sabido(b, i2);
      if (!f2) break;
      const outro = b.slice(i2, f2).replace(/\s+/g, ' ');
      if (!juntos.has(chave([...partes, outro]))) break;
      const t2 = em(TAM, b, f2);
      // Com "e", só é um comprimido quando um deles não existe sozinho, ou quando o tamanho é de dois: "50/12,5 mg".
      if (l[1] === 'e' ? tam || !([...partes, outro].some((x) => nunca.has(x)) || /\d ?[/+] ?\d/.test(t2?.[0] ?? '')) : tam && !t2) break;
      partes.push(outro);
      fim = f2;
      tam = tamanho() || tam;
    }
  } else {
    const m = em(/[a-z][a-z-]{3,}/y, b, p);
    if (!m || VAZIA.test(m[0]) || CUIDADO.test(m[0])) return null;
    fim = p + m[0].length;
    const um = fim, mais = em(/ (?:com )?([a-z]{3,})/y, b, fim);
    // Duas palavras só quando a dose vem logo depois delas.
    if (!em(TAM, b, fim) && mais && !VAZIA.test(mais[1]!)) {
      fim += mais[0].length;
      if (!em(TAM, b, fim) && !em(COMO, b, fim) && !em(QUALI, b, fim)) fim = um;
    }
    if (fim === um) soma(QUALI);
    tam = tamanho();
  }
  if (!tam && !mgAntes) soma(SEM_UNIDADE);
  if (!sabe && !tam && !livre && !qtd && !mgAntes && !em(COMO, b, fim)) return null;
  return { ini: p, fim, sabe, tam: tam || Boolean(mgAntes), qtd, mgAntes, de };
}
const limpo = (t: string): string => t.replace(/\|+/g, ' ').replace(/\s+/g, ' ').replace(/^[\s,.:;/+-]+|[\s,.:;+-]+$/g, '').replace(/\s+(?:e|mais|com|ou)$/i, '').trim();
/** "8/8h", "2 cp", "3x dia": o jeito curto de escrever vira a frase que a receita já sabe ler. */
export function comoSeEscreve(t: string): string {
  return t
    .replace(/\b(?:de )?(\d{1,2}) ?\/ ?(\d{1,2})(?: ?h(?:s|rs|oras?)?)?\b/gi, 'de $1 em $2 horas').replace(/\b(\d{1,2}) (em|a cada) (\d{1,2})(?! ?(?:h|dias|semanas)|\d)/gi, '$1 $2 $3 horas').replace(/\b(\d{1,2}) em (\d{1,2}) ?hs?\b/gi, '$1 em $2 horas')
    .replace(/\b(1|uma?) (?:cps?|cpr|comp)\b\.?/gi, '1 comprimido').replace(/\b(\d+) (?:cps?|cpr|comp)\b\.?/gi, '$1 comprimidos').replace(/\bcaps\b\.?/gi, 'cápsulas').replace(/\b(\d+) ?gts\b\.?/gi, '$1 gotas')
    .replace(/\b(\d+) ?x ?(?:ao |por |no |\/ ?)?dia\b/gi, (_, n: string) => `${n} ${n === '1' ? 'vez' : 'vezes'} por dia`).replace(/\s+/g, ' ').trim();
}

const nada = (): Lida => ({ itens: [], duvida: [], manda: false });
/** Uma frase, sem ponto nem quebra de linha. `b` é a mesma frase sem acento, quando quem chama já a tem. */
export function leFrase(cru: string, prova: Prova, b = semAcento(cru)): Lida {
  // Letra com acento solto muda o tamanho e tiraria o nome do lugar.
  if (b.length !== cru.length) return nada();
  type Aberto = Omit<Lido, 'como' | 'nome' | 'ate'> & { ate: number; n: Nome; solto: boolean };
  const abertos: Aberto[] = [], duvida: string[] = [];
  let modo: 'nada' | 'manda' | 'solto' | 'fora' = 'nada', manda = false, cursor = 0, recomeca = 0;
  const aberto = (): Aberto | undefined => { const x = abertos.at(-1); return x && x.ate < 0 ? x : undefined; };
  const fecha = (em: number): void => { const x = aberto(); if (x) x.ate = em; };
  const abre = (n: Nome, de: number, antes: number, solto: boolean): void => {
    fecha(antes);
    abertos.push({ n, ini: n.ini, fim: n.fim, de, ate: -1, solto });
    cursor = n.fim;
  };
  const ligas = [...b.matchAll(LIGA)].map((m) => ({ de: m.index, ate: m.index + m[0].length, com: /\bcom\b|junto/.test(m[0]), por: /\bpor\b/.test(m[0]), verbo: 0 }));
  const verbos = [...b.matchAll(VERBO)].map((m) => ({ de: m.index, ate: m.index + m[0].length, com: false, por: false, verbo: m[0].startsWith('inici') ? 2 : 1 }));
  const fimDa = (p: number): number => Math.min(ligas.find((l) => l.de >= p && !l.com && !l.por)?.de ?? b.length, verbos.find((v) => v.de > p)?.de ?? b.length);
  /** Há um remédio dito neste pedaço? */
  const dito = (p: number, ate: number): Nome | null => {
    for (const m of b.slice(p, ate).matchAll(/(?<![a-z0-9-])[a-z]/g)) {
      const n = nomeEm(b, p + m.index, false);
      if (n && (n.sabe ? !NA_COMIDA.test(b.slice(n.ini, n.fim)) : n.tam)) return n;
    }
    return null;
  };
  const talvez = (n: Nome): void => {
    if (QUER_TOMAR.test(b.slice(n.fim, fimDa(n.fim)))) duvida.push(cru.slice(n.ini, n.sabe ? sabido(b, n.ini) || n.fim : n.fim).trim());
    cursor = n.fim;
  };

  const ini = ROTULO.exec(b)![0].length + (prova === 'ordem' ? /^(?:[\s|,.:;-]+|(?:de|do|da|o|a|os|as|um|uma|uso de|com|remedio)(?=[\s|]))*/.exec(b.slice(ROTULO.exec(b)![0].length))![0].length : 0);
  if (em(FICA_FORA, b, ini)) modo = 'fora';
  else if (prova !== 'nao' && !verbos.some((v) => v.de === ini)) {
    const n = nomeEm(b, ini, prova === 'ordem');
    if (n && (prova === 'dose' ? n.tam && JEITO.test(b.slice(n.fim)) : true)) {
      modo = 'solto';
      abre(n, n.de, ini, true);
    }
  }
  for (const x of [...ligas, ...verbos].sort((p, q) => p.de - q.de || q.verbo - p.verbo)) {
    if (x.de < cursor) continue;
    if (x.verbo) {
      const primeira = /^\w+o\b/.test(b.slice(x.de)), ligado = /(?:,|\be)\s*(?:(?:e|entao|hoje|agora|por isso)\s+)*$/.exec(b.slice(recomeca, x.de));
      let antes = b.slice(recomeca, x.de);
      if (ligado && primeira && !/^\s*(?:se|caso(?! (?:de|clinico)\b)|quando)\b/.test(antes)) {
        recomeca = x.de;
        antes = '';
      } else if (ligado) {
        // "Suspender losartana e iniciar valsartana": parar um e começar o outro são duas decisões, as duas tomadas.
        const semParar = antes.replace(PARAR, ' ');
        if (semParar !== antes && ![NEGA, RELATO, TALVEZ].some((r) => r.test(semParar))) {
          recomeca = x.de;
          antes = '';
        }
      }
      const pode = ![NEGA, TIRA, RELATO, TALVEZ].some((r) => r.test(antes.replace(JEITO_DE_TOMAR, ' ')));
      const n = nomeEm(b, x.ate, x.verbo === 1 || sabidos.size < 2 || DE_REMEDIO.test(b.slice(x.ate))) ?? (x.verbo === 1 ? dito(x.ate, fimDa(x.ate)) : null);
      if (!n) {
        // "Prescrevo fisioterapia e dipirona": o verbo vale para o que vem depois. "Início hoje" é só jeito de tomar.
        if (pode && x.verbo === 1 && !aberto()) { modo = 'manda'; manda = true; }
        continue;
      }
      if (x.verbo === 2 && !DE_REMEDIO.test(b.slice(x.de))) continue;
      if (pode) {
        // A frase volta inteira só quando não há outro remédio antes dela.
        abre(n, abertos.length ? x.de : recomeca || ROTULO.exec(b)![0].length, x.de, false);
        modo = 'manda';
        manda = true;
      } else {
        fecha(x.de);
        modo = 'fora';
        cursor = n.fim;
      }
      continue;
    }
    if (modo === 'nada' || (x.por && modo !== 'fora')) continue;
    if (em(OUTRA_DECISAO, b, x.ate)) {
      fecha(x.de);
      modo = 'fora';
      continue;
    }
    if (em(FICA_FORA, b, x.ate)) {
      const ate = fimDa(x.ate), n = dito(x.ate, ate);
      JEITO_DE_TOMAR.lastIndex = 0;
      if (n && !(JEITO_DE_TOMAR.exec(b.slice(x.ate, ate))?.index === 0 && !/\b(?:troc|substitu|inici)/.test(b.slice(x.ate, ate)))) {
        fecha(x.de);
        modo = 'fora';
        cursor = ate;
      }
      continue;
    }
    // Palavra sozinha, logo depois de outro nome sozinho: "amoxicilina e fulanol".
    const a = aberto(), so = Boolean(a && !limpo(b.slice(a.fim, x.de)) && !x.com) && /^[a-z-]{5,}\s*(?:$|[,;|+]| e )/.test(b.slice(x.ate));
    const n = nomeEm(b, x.ate, so);
    if (!n || (x.com && !n.tam && !n.qtd && !em(COMO, b, n.fim)) || (NA_COMIDA.test(b.slice(n.ini, n.fim)) && !n.qtd)) continue;
    if (modo === 'fora') talvez(n);
    else abre(n, n.de, x.de, modo === 'solto');
  }
  fecha(b.length);
  const ruim = abertos.some((x) => {
    const j = b.slice(x.fim, x.ate).replace(JEITO_DE_TOMAR, ' ');
    return TIRA.test(j) || (x.solto && (NEGA.test(j) || RELATO.test(j)));
  });
  // "Losartana e AAS, suspender": não dá para saber se vale para um ou para todos. Nenhum entra, e a tela diz quais são.
  if (ruim) return { itens: [], duvida: abertos.length > 1 ? abertos.map((x) => cru.slice(x.ini, x.fim).trim()) : duvida, manda };
  return {
    itens: abertos.map(({ n, ini: i, fim, de, ate }) => ({
      nome: [cru.slice(i, fim).trim(), n.mgAntes].filter(Boolean).join(' '),
      como: comoSeEscreve(limpo([n.qtd && cru.slice(n.de, n.de + n.qtd.length), cru.slice(fim, ate)].filter(Boolean).join(' '))),
      ini: i, fim, de, ate,
    })),
    duvida, manda,
  };
}

/* ---------- a segunda trava ---------- */
type DoItem = { nome: string; instrucao: string };
/** O remédio citado como horário ou cuidado, e não como outra coisa a tomar: "1 hora antes do omeprazol", "não usar com AAS". */
const CITADO = /\b(?:antes|depois|longe|apos|distante|perto)(?: d)?(?: ?[aeo]s?)?\s*$/;
const PROIBE = /\b(?:nao|nunca|evit\w*|sem)\b/;
/** Fala de outro remédio sem dizer que é desta receita: "suspender a dipirona", "junto com o omeprazol". Não prende aqui: o servidor pergunta, e a pessoa confirma ao assinar. */
const SO_CITA = /\b(?:suspen|interromp|cancel|retir|substitu|troc|associad|parar|mant(?:er|en|em|id)|lugar|junto)/;
/**
 * Não depende de como a frase foi separada: olha o jeito de tomar que vai para o papel e procura, palavra por palavra, o
 * nome de outro remédio. Com ele ali, a receita não assina.
 */
export function outroDentro(i: DoItem): { nome: string; de: number; fim: number } | null {
  const b = semAcento(i.instrucao);
  if (b.length !== i.instrucao.length) return i.instrucao === i.instrucao.normalize('NFC') ? null : outroDentro({ ...i, instrucao: i.instrucao.normalize('NFC') });
  const dele = new Set(semAcento(i.nome).split(/[^a-z0-9]+/).filter((x) => x.length > 3));
  for (const m of b.matchAll(/(?<![a-z0-9-])[a-z]/g)) {
    const n = nomeEm(b, m.index, false);
    if (!n || n.qtd || n.mgAntes) continue;
    const nome = b.slice(n.ini, n.fim), antes = b.slice(0, n.ini);
    const ligado = /(?:^|[,;+.]|\b(?:e|ou|mais|com|a|ao|tambem))\s*$/.test(antes);
    if (!(n.sabe ? !NA_COMIDA.test(nome) : n.tam && ligado)) continue;
    if (nome.split(/[^a-z0-9]+/).some((x) => dele.has(x))) continue;
    const quer = n.tam || Boolean(em(COMO, b, n.fim));
    if (CITADO.test(antes) || (!quer && PROIBE.test(antes.split(/[,;.]/).at(-1)!))) continue;
    if (n.sabe && SO_CITA.test(antes.split(/[,;.]/).at(-1)!)) continue;
    return { nome: i.instrucao.slice(n.ini, n.fim).trim(), de: n.ini, fim: n.fim };
  }
  return null;
}
/** Corta no lugar: o que fica com este remédio e o que vira outro item. */
export function separaDele(i: DoItem): { fica: string; sai: { nome: string; como: string } } | null {
  const o = outroDentro(i);
  if (!o) return null;
  const t = i.instrucao.normalize('NFC');
  return { fica: limpo(t.slice(0, o.de).replace(/[\s,;+]*(?:\b(?:e|ou|mais|com|junto|associad[oa]s?|a|ao|o|tamb[eé]m)[\s,;+]*)*$/i, '')), sai: { nome: o.nome, como: comoSeEscreve(limpo(t.slice(o.fim))) } };
}

/** Separa o remédio e o jeito de tomar de uma frase que já se sabe ser de um remédio. */
export function doTexto(frase: string): { nome: string; como: string } | null {
  const x = leFrase(frase.normalize('NFC'), 'sim').itens[0];
  return x ? { nome: x.nome, como: x.como } : null;
}
