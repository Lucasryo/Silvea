import { SO_PEDIDO } from '../atendimento/pedido';
import { semAcento } from '../nucleo/texto';

/**
 * Quais remédios uma frase manda tomar, e o que é de cada um. É a única leitura de remédio do sistema: servem-se dela a
 * margem da consulta, a receita e o Assistente. Por regras, a mesma frase dá sempre a mesma resposta. Nunca completa nem
 * sugere dose, e nunca reescreve: `como` é um pedaço só da frase, letra por letra, e o que ela deixa em dúvida volta em
 * `duvida`, para a pessoa decidir.
 */
export interface Lido {
  nome: string;
  /** O jeito de tomar, como está escrito. Com condição ou quantidade antes do nome, começa nela e leva o nome junto. */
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
/** As listas que a leitura por palavras (`corta.ts`) consulta. */
export const listas = (): { tem: (nome: string) => boolean; junto: (nomes: string[]) => boolean; nuncaSo: (nome: string) => boolean; /** Muda quando as listas chegam. */ versao: unknown } => ({ versao: sabidos, tem: (n) => sabidos.has(n), junto: (v) => juntos.has(chave(v)), nuncaSo: (n) => nunca.has(n) });
/** O nome está na lista dos remédios conhecidos. */
export const conhece = (nome: string): boolean => sabidos.has(semAcento(nome).trim());
/** Também estão na comida e no exame: só são remédio com o tamanho escrito. */
export const NA_COMIDA = /^(?:ureia|zinco|calcio|ferro|potassio|sodio|cafeina|magnesio|glicose|soro fisiologico)$/;

/* ---------- as palavras ---------- */
/** O que segue o remédio e diz quanto: "1 comprimido", "20 gotas". */
export const DOSE = 'comprimidos?|cps?|cpr|comp|capsulas?|caps|gotas?|gts|ml|jatos?|ampolas?|saches?|colher(?:es)?|adesivos?|puffs?|unidades?|ui|aplicac(?:ao|oes)|inalac(?:ao|oes)|doses?|supositorios?|ovulos?|drageas?|envelopes?|canetas?|pumps?|borrifadas?';
const N = '\\d+(?:[.,]\\d+)*';
/** "50 mg/kg/dia" e "40 mg/dia" dizem quanto por peso ou por dia: não é o tamanho de um comprimido nem a força de um vidro. */
const POR_PESO = '(?! ?\\/ ?(?:kg|m2|dia\\b|d\\b|dl|sem))';
/** O número ditado: "vinte e cinco miligramas". */
const DITO = '(?:(?:cem|cento|duzent[oa]s|trezent[oa]s|quatrocent[oa]s|quinhent[oa]s|seiscent[oa]s|setecent[oa]s|oitocent[oa]s|novecent[oa]s|mil|vinte|trinta|quarenta|cinquenta|sessenta|setenta|oitenta|noventa|dez|doze|quinze|um|dois|duas|tres|quatro|cinco|seis|sete|oito|nove)(?: e )?)+ ?(?:miligramas?|microgramas?|gramas?)';
const UM_TAM = `(?:${DITO}|${N} ?(?:mg|mcg|ug|g|ui|%|meq|miligramas?|microgramas?|gramas?))(?![a-z])${POR_PESO}(?: ?\\/ ?(?:${N})? ?(?:ml|g|dose|gota|jato)(?![a-z]))?`;
const TAM = new RegExp(`\\s+(?:de )?(?:${N} ?[/+] ?)?${UM_TAM}(?: ?[/+] ?${UM_TAM})?`, 'y');
/** "875/125" e "50/12,5" logo depois do nome: os dois tamanhos de um comprimido só. Data e pressão não chegam aqui. */
const DOIS_TAM = /\s+(?:\d{2,4} ?\/ ?\d{1,4},\d+|\d{2,4}(?:,\d+)? ?\/ ?(?:3[2-9]|[4-9]\d|\d{3,4})|(?:3[2-9]|[4-9]\d|\d{3,4}) ?\/ ?\d{1,4})(?![\d/.,]*\d| ?h\b| ?\/)/y;
const PESO = new RegExp(`\\s+(?:de )?${N} ?(?:mg|mcg|ug|g|ui) ?\\/ ?(?:kg|m2|dia\\b|d\\b)`, 'y');
const DE_PARA = new RegExp(`\\s+(?:de ${N} ?(?:mg|mcg|ug|g|ui)? )?para(?=\\s)`, 'y');
const SEM_UNIDADE = new RegExp(`\\s+\\d{2,}(?:[.,]\\d+)*(?![\\d.,]*\\d| ?(?:\\/|em\\b|x\\b|vez|a cada|dias?\\b|semanas?\\b|mes|h\\b|hs\\b|horas?\\b|(?:mg|mcg|ug|g|kg|${DOSE})\\b))`, 'y');
/** O sal escrito depois do nome, que a lista não traz junto: "alendronato de sódio". */
const COM_SAL = /\s+(?:de )?(?:sodio|potassio|calcio|magnesio|benzatina)(?![a-z])/y;
const QTD = new RegExp(`(?:(\\d+(?:,\\d+)?|um|uma|dois|duas|tres|meio|meia) ?(?:${DOSE})|${UM_TAM}) de `, 'y');
const SAL = /(?:(?:di)?cloridrato|bromidrato|maleato|besilato|succinato|tartarato|hemitartarato|fosfato|sulfato|acetato|propionato|dipropionato|furoato|valerato|nitrato|mesilato|fumarato|hemifumarato|citrato|oxalato|decanoato|enantato) d[eo] /y;
const QUALI = /(?:\s+(?:sodic[oa]|potassic[oa]|calcic[oa]|magnesic[oa]|dissodic[oa]|monoidratad[oa]|tri-?hidratad[oa]|retard|xr|sr|lp|od|cr|er|la|mups|flash|duo|plus|forte|infantil|pediatric[oa]|gotas|xarope|creme|pomada|gel|spray|colirio|solucao|suspensao|xampu|shampoo|locao|unguento|injetavel|sublingual|efervescente|nph|regular|lispro|degludeca|nasal|sl|t4|clav|bd|dt|f|susp|xpe|gts)\b(?! por\b))+/y;
/** Insulina se conta em unidades: "Lantus 24 UI" é quanto aplicar. Lista que pede leitura de profissional; nomes de bula da Anvisa. */
const INSULINA = /^(?:insulina|nph|lantus|basaglar|toujeo|tresiba|levemir|novorapid|novolin|humalog|humulin|apidra|fiasp)\b/;
/** "Xarope de guaco", "pomada de mupirocina": o nome é o que vem depois da forma. */
const FORMA_DE = /(?:xarope|pomada|creme|colirio|spray|gel|solucao|suspensao|injecao|locao) (?:d[eao] )?(?=[a-z]{4})/y;
/** Jeito de tomar logo depois do nome: prova que a palavra de antes é um remédio, mesmo fora da lista. */
export const COMO = new RegExp(`\\s*,?\\s+(?:(?:(?:\\d+ e )?[13]\\/[24](?: de)?|[½¼¾]|${N}|um|uma|dois|duas|meio|meia) ?(?:${DOSE})\\b|(?:de )?(\\d+) ?(?:\\/|em|h\\/) ?\\1(?![\\d/]) ?h?)`, 'y');
/** Palavra de tempo, de comida, de medida e de ligação: nunca é o começo de um remédio. */
const VAZIA = /^(?:fica\w*|segue|seguir|sigo|continu\w*|mant\w+|faco|dou|passo|libero|deixo|renov\w*|prescrev\w*|receit\w*|inici\w*|associ\w*|acrescent\w*|para|pela|pelo|pelos|pelas|hoje|amanha|ontem|agora|entao|depois|antes|durante|quando|caso|cada|todo|todos|toda|todas|dia|dias|diari\w*|semana\w*|mes|meses|hora|horas|noite|noites|manha|manhas|tarde|tardes|cafe|almoco|jantar|lanche|jejum|deitar|dormir|acordar|segunda|terca|quarta|quinta|sexta|sabado|domingo|feira|janeiro|fevereiro|marco|abril|maio|junho|julho|agosto|setembro|outubro|novembro|dezembro|agua|leite|suco|soro|comida|refeic\w+|aliment\w+|comprimid\w*|capsul\w*|gota\w*|sache\w*|ampola\w*|jato\w*|colher\w*|adesivo\w*|unidade\w*|dose\w*|caixa\w*|frasco\w*|total\w*|seguir|espacador\w*|mascara|maxim\w+|minim\w+|inicial\w*|final|seguid\w*|intervalo\w*|pausa|uso|usar|tomar|tome|passar|aplicar|pingar|inalar|dissolver|diluir|completar|aument\w+|reduz\w*|diminu\w+|mante\w*|continu\w*|troc\w+|suspen\w*|evit\w*|parar|depend\w+|conforme|sempre|ainda|tambem|apenas|somente|outro|outra|outros|outras|mais|menos|meio|meia|metade|dois|duas|tres|quatro|cinco|seis|sete|oito|nove|melhora\w*|piora\w*|dor|dores|febre|tosse|enjoo|nausea\w*|peso|glicose|glicemia|pressao|alvo|meta|temperatura|paciente|retorno|exame\w*|hemograma|favor|conduta|receita|ordem|nega|refere|relata|queixa|boca|olho|olhos|nariz|narina|pele|local|lado|direito|esquerdo|contínuo|continuo|via|oral|sintoma\w*|necessario|precisar|ele|ela|seu|sua|este|esta|esse|essa|isso|sem|com|por|que|nao|nem|bem|boa|bom)$/;
/** Cuidado que se inicia ou se prescreve e não é remédio. */
const CUIDADO = /^(?:fisio|psico|fono|terap|exercic|ativid|caminh|along|repous|dieta|hidrat|gelo|compress|curativ|banho|acompanh|tratam|desmam|investig|reabilit|oculos|lente|palmilha|atestad|pedido|orienta|medicac|medicam|remedio|cuidad|higien|massag|sessao|sessoes|perda|control|monitor|observ|afastam|descanso|protetor|vacina|cessa|sono|musculac|natac|pilates|yoga)/;

/* ---------- a decisão ---------- */
export const NEGA = /\b(nao|sem|nem|nega|negou|nenhum|nenhuma|dispenso|suspendo|cancelo|recusa|recusou|evitar)\b/;
export const RELATO = /\b(veio|trouxe|teve|recebeu|fez|ultimo|ultima|anterior|ja tem|pede|pediu|quer|perguntou|usava|tomava)\b/;
/** O que tira o remédio da receita, dito antes ou depois dele. */
export const TIRA = /\b(nao|nunca|jamais|evit\w*|suspen\w+|cancel\w+|recus\w+|interromp\w+|parar|paro|parou|retir\w+|deix\w+ de|contraindic\w+|dispens\w+)\b/;
/** Só se pensou nele: o verbo que vem depois não manda tomar. */
const PENSOU = /\b(?:cogit\w+|talvez|consider\w+|avali\w+|discut\w+|pens(?:o|ar|ei|ando|ad[oa])|quis|traz|antig[oa])\b/;
/** Ainda não é decisão: quem atende só está pensando, ou depende de outra coisa. */
const TALVEZ = /\b(se|caso(?! (?:de|clinico)\b)|quando|talvez|consider\w+|avali\w+|discut\w+|pens\w+|cogit\w+|possibilidade|orientad[oa] a)\b/;
/** "Não passar de 4 por dia" e "evitar sol" são jeito de tomar, não recusa do remédio. */
const JEITO_DE_TOMAR = /\b(?:se|caso) [^.;]{2,40}?,? (?:parar|suspender|interromper)\b|\b(?:nao|nunca|evitar|sem)\s+(?:(?:passar|ultrapassar|exceder|pausa\w*|mastigar|partir|abrir|dirigir|beber|pular|misturar|suspender|interromper|parar|repetir|engolir)\b|(?:tomar|usar|aplicar|passar)\s+(?:com|junto|em jejum|antes|depois|mais (?:de|que)|n[oa]s?|em|perto|sobre)\b|(?:o |a )?(?:sol|alcool|bebida\w*|leite|jejum|exposicao|acucar)\b)|\b(?:se|caso|quando) nao \w+|\b(?:suspender|parar|interromper) (?:se|caso|em caso)\b|\b(?:dias?|semanas?) (?:e|ate) (?:parar|suspender|interromper|retirar)\b/g;
const PARAR = /\b(?:suspen\w+|paro|parar|retir\w+|interromp\w+|cancel\w+|substitu\w+|troc\w+)\b/g;
/** Fala de um remédio que não entra nesta receita: parado, trocado, mantido, em uso ou só se algo acontecer. */
const FICA_FORA = /(?:(?:eu|vou|ja|tambem|por ora|ela|ele|paciente)\s+)*(?:nao|nem|nunca|sem|evit\w*|suspen\w+|cancel\w+|interromp\w+|par(?:ar|o|e|ou)|retir\w+|dispens\w+|contraindic\w+|troc\w+|substitu\w+|mant(?:er|enho|em|ido|ida)|segue|segu(?:ir|e) com|continu\w+|usa|usava|toma|tomava|em uso|faz uso|se|caso|quando)\b/y;
/** O jeito de tomar acaba onde começa o pedido de exame, o retorno ou o papel: a folha que a pessoa leva não diz "solicito hemograma". */
const OUTRA_DECISAO = /(?:solicit\w+|peco|requisit\w+|retorno|retornar|rto|reavali\w+|revejo|encaminh\w+|atestado|afast\w+|oriento)\b/y;
const VERBO = /\b(?:renov(?:o|ar|e)|prescrev(?:o|er|a)|receit(?:o|ar|e)|inici(?:o|ar|e)|comecar|associ(?:o|ar|e)|acrescent(?:o|ar|e))\b\s*:?\s*(?:(?:o|a|os|as|uso de|um|uma|tambem|hoje|agora|entao|(?:para|pra) (?:mim|el[ea])|ai)\b\s*)*/g;
/** Estes também se dizem de alta, de peso e de exame: só valem com um remédio conhecido, ou com tamanho, e um jeito de tomar. */
const VERBO_SOLTO = /\b(?:(?:troc|substitu)\w+\s+(?:[oa]s?\s+)?[a-z0-9 ]{3,40}?\s+(?:por|pel[oa])|(?:deixo|deixei|fica|segue|faco|entrego)\s+(?:a\s+|uma?\s+)?(?:receita|prescricao)(?:\s+(?:de|com|para|do|da))?|deixo\s+prescrit[oa]|(?:receitad|prescrit|iniciad|associad|acrescentad)[oa]s?(?!\s+(?:pel[oa]|por|n[oa]|em|a|ao|com)\b)|passo|dou|libero|entro com|aumento|reduzo|ajusto|(?:oriento|recomendo|indico|sugiro)(?:\s+(?:usar|tomar|uso de|fazer|iniciar))?|vou\s+(?:passar|dar|liberar|deixar|receitar|prescrever|iniciar|comecar|entrar com|aumentar|reduzir|ajustar|associar|acrescentar))\b\s*:?\s*(?:(?:o|a|os|as|uso de|um|uma|tambem|hoje|agora|entao|dose d[eao]|com)\b\s*)*/g;
/** Quem receitou foi outra pessoa, ou foi antes: é história, e não receita de hoje. */
const DE_OUTRO = /\b(?:pel[oa] (?!manha|noite|tarde)|upa|pronto.?socorro|outr[oa] (?:medic|servic|hospital)\w*|colega|anteriormente|ontem|semana passada|mes passado|na sala|no consultorio)/;
/** Tudo se inicia, até dor: com esse verbo, só com dose, forma ou hora de tomar. */
const DE_REMEDIO = /\d\s*(?:mg|mcg|ui|ml|g)\b|\b(?:mili|micro)gramas?\b|\b(?:comprimid|capsul|gota|jato|sache|ampola|dragea|pomada|colirio)|\d+ em \d+ h|\d+\/\d+ ?h/;
const JEITO = /(?:apos|depois) (?:d?o )?(?:almoco|jantar|cafe)|\d+ em \d+ (?:horas|h\b)|(?<![\d/])(\d+) ?(?:h ?)?\/ ?\1(?![\d/]) ?h?|\d+ ?x ?(?:ao|por|\/)? ?d(?:ia)?\b|(?:\d+ ?x|vez(?:es)?) ?(?:por|na|\/) ?sem|dose unica|\d ?(?:cps?|caps?|gts?|amps?|ui|ml|jatos?|puffs?|ampolas?)\b|ampola|jato|caneta|pump|\bas \d|uso continuo|jejum|antes d[oe]|no (?:almoco|jantar|cafe)|\bpor dia|\/dia|cada \d+ h|vez(?:es)? (?:ao|por) dia|de manha|pela manha|a noite|ao deitar|por \d+ (?:dias|semanas|meses)|comprimido|\bcps?\b|capsula|gotas|se dor|se febre/;
/** Com hora ou prazo, alguém quis que fosse tomado: fora do lugar, vira dúvida, e não silêncio. */
const QUER_TOMAR = /\d+ em \d+ ?h|\d ?x ?(?:por |na |\/ ?)?sem|vez(?:es)? por semana|(?<![\d/])(\d+)\/\1(?![\d/]) ?h?\b|vez(?:es)? (?:ao|por) dia|\d ?x ?(?:ao|por|\/)? ?dia|por \d+ (?:dias|semanas|meses)/;
/** Logo depois do nome: pomada e colírio não trazem tamanho, e quem escreve o jeito de usar já prescreveu. */
/** Nome que a lista não tem: só com a quantidade, a forma ou o verbo de usar logo depois, e com a hora. */
const MARCA_NOVA = /^[a-z][a-z-]{4,}(?<!ndo|ou|ava|aram|idas?|adas?)$/;
const APLICA = /[\s,:]+(?:(?:spray|pomada|creme|colirio|gel|xarope)\b[\s,]*)?(?:aplicar|passar|pingar|inalar|\d+ ?(?:jatos?|gotas?|puffs?|ampolas?|ml|aplicac\w+|comprimidos?|cps?|capsulas?))\b/y;
const JA_USA = /[\s,:]+(?:aplicar|passar|pingar|inalar|usar|tomar|\d ?x\b|(?:\d|uma?|duas|tres) vez(?:es)?\b)/y;
const ROTULO = /^(?:\s*(?:[-\u2013•*·]|\d{1,2} ?[.)º°-](?!\d)))?\s*(?:(?:conduta|cd|receita|prescricao|rp)\s*:\s*)?(?:[-\u2013•*·]\s*)?/;
const LIGA = /\s*(?:[,;|\n]|\+|\be\b|\bmais\b(?! (?:de|que|ou)\b)|\bassociad[oa]s? (?:a|ao|com)\b|\bjunto (?:com|a|ao)\b|\balem d[aeo]\b|\bcom\b|\bpor\b)[\s,|]*(?:(?:e|mais|tambem|ainda|entao|o|a|os|as|um|uma|uso de)\b[\s,|]*)*/g;
const LIGA_NOMES = /\s*(\+|\/|\bcom\b|\be\b|\bassociad[oa]s? (?:a|ao|com)\b)\s*|\s+/y;

/** Procura a partir de `p`, e não adiante. */
export function em(r: RegExp, b: string, p: number): RegExpExecArray | null {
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
interface Nome { ini: number; fim: number; /** Está na lista. */ sabe: boolean; /** Traz o tamanho: "500 mg". */ tam: boolean; /** Traz quanto por peso ou por dia, que não é tamanho. */ peso: boolean; /** O que foi dito antes do nome: "1 comprimido de". */ qtd: string; mgAntes: string; de: number }
/** Não começam nome de remédio: contam o que já houve, ou dizem de quando em diante. */
const CONTA_HISTORIA = /^(?:(?:partir|contar) d[eoa]|us(?:a|ava|ou|ando)|tom(?:a|ava|ou|ando)|recus\w+|suspen\w+|parou|mant\w+|continua\w*|retir\w+|neg(?:a|ou)|trouxe|recebeu|refere)\b/;
/** O remédio que começa em `p`. `livre` aceita palavra sem dose nenhuma, porque o verbo de antes já disse o que ela é. */
export function nomeEm(b: string, p: number, livre: boolean): Nome | null {
  const de = p, q = em(QTD, b, p);
  if (q) p += q[0].length;
  const qtd = q?.[1] ? q[0].slice(0, -4) : '', mgAntes = q && !q[1] ? q[0].slice(0, -4) : '';
  const sal = em(SAL, b, p);
  let dele = p + (sal?.[0].length ?? 0), fim = sabido(b, dele);
  if (!fim && sal) fim = sabido(b, (dele = p));
  const daForma = fim ? null : em(FORMA_DE, b, p);
  if (daForma) fim = sabido(b, (dele = p + daForma[0].length));
  const sabe = fim > 0;
  const soma = (r: RegExp): boolean => { const m = em(r, b, fim); if (m) fim += m[0].length; return Boolean(m); };
  const tamanho = (): boolean => {
    // "Insulina 10 UI antes do café": ali a UI é quanto aplicar, e não o tamanho.
    const m = em(TAM, b, fim);
    if (!m || (INSULINA.test(b.slice(dele, fim)) && /ui$/.test(m[0]))) return false;
    fim += m[0].length;
    return true;
  };
  let tam = false;
  if (!sabe && CONTA_HISTORIA.test(b.slice(p))) return null;
  // "Aumento sertralina de 50 para 100 mg": o tamanho é o de depois do "para".
  const muda = (): boolean => { const m = em(DE_PARA, b, fim); if (m && em(TAM, b, fim + m[0].length)) fim += m[0].length; return tamanho(); };
  /** O que se soma ao nome e a lista não traz junto: "losartana + hctz 50/12,5", "amoxi+clav 875/125". */
  const somado = (): boolean => {
    const m = em(/\s?\+\s?[a-z]{3,}(?:\s?\+\s?[a-z]{3,})?/y, b, fim), ate = m ? fim + m[0].length : 0;
    if (!m || !(em(DOIS_TAM, b, ate) || (/^\+\S+$/.test(m[0]) && !em(/ ?\+/y, b, ate)) || /\d ?[/+] ?\d/.test(em(TAM, b, ate)?.[0] ?? ''))) return false;
    fim = ate;
    return true;
  };
  if (sabe) {
    const partes = [b.slice(dele, fim).replace(/\s+/g, ' ')];
    soma(COM_SAL);
    soma(QUALI);
    tam = muda();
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
    if (!tam && somado()) tam = tamanho();
  } else {
    const forma = em(FORMA_DE, b, p), m = em(/[a-z][a-z-]{3,}|[a-z]{3}(?=\+[a-z]{3}| \d+ ?ui\b)/y, b, (dele = p + (forma?.[0].length ?? 0)));
    if (!m || VAZIA.test(m[0]) || CUIDADO.test(m[0])) return null;
    fim = dele + m[0].length;
    const um = fim, mais = em(/ (?:com )?([a-z]{3,})/y, b, fim);
    // Duas palavras só quando a dose vem logo depois delas.
    if (!somado() && !em(TAM, b, fim) && mais && !VAZIA.test(mais[1]!)) {
      fim += mais[0].length;
      if (!em(TAM, b, fim) && !em(COMO, b, fim) && !em(QUALI, b, fim)) fim = um;
    }
    if (fim === um) soma(QUALI);
    tam = muda();
  }
  if (!tam) tam = soma(DOIS_TAM);
  const peso = !tam && Boolean(em(PESO, b, fim));
  if (!tam && !peso && !mgAntes) soma(SEM_UNIDADE);
  if (!sabe && !tam && !peso && !livre && !qtd && !mgAntes && !em(COMO, b, fim)) return null;
  return { ini: p, fim, sabe, tam: tam || Boolean(mgAntes), peso, qtd, mgAntes, de };
}
/** O que vem antes do nome e não muda o que se toma: o verbo, o artigo, o rótulo. O resto vai para o papel. */
const SO_MANDA = /(?:[\s,.:;|()+•*·\u2013-]+|\d{1,2} ?[.)º°-](?!\d)|(?:conduta|cd|receita|prescricao|rp|prescrev\w+|receit\w+|inici\w+|renov\w+|associ\w+|acrescent\w+|troc\w+|substitu\w+|aument\w+|reduz\w*|ajust\w+|orient\w+|recomend\w+|indic\w+|sugiro|deix\w+|fica|segue|faco|fazer|entreg\w+|passo|passar|dou|dar|liber\w+|entr(?:o|ar) com|vou|comec\w+|introduz\w+|tomar|tome|usar|use|aplicar|aplique|hoje|agora|entao|tambem|mim|ele|ela|quero|preciso|e|mais)(?![a-z]))*/y;
const SO_LIGA = /(?:[\s,:]+|(?:d[eoa]|[oa]s?|uma?|com|por|para|uso|remedio|ainda|dose|receita)(?![a-z]))*/y;
export const limpo = (t: string): string => t.replace(/\|+/g, ' ').replace(/\s+/g, ' ').replace(/^[\s,.:;/+-]+|[\s,.:;+-]+$/g, '').replace(/\s+(?:e|mais|com|ou)$/i, '').trim();
/** Onde começa o que se diz antes do nome em `ini`. Nada que importe: vazio. `teto`: a quantidade que já se leu. */
function desdeOnde(b: string, desde: number, ini: number, teto: number): number | null {
  const ate = b.slice(0, teto), p = desde + em(SO_MANDA, ate, desde)![0].length;
  return /[a-z0-9]/.test(b.slice(p + em(SO_LIGA, ate, p)![0].length, ini)) ? p : null;
}
const nada = (): Lida => ({ itens: [], duvida: [], manda: false });
/** Uma frase, sem ponto nem quebra de linha. `b` é a mesma frase sem acento, quando quem chama já a tem. */
export function leFrase(cru: string, prova: Prova, b = semAcento(cru)): Lida {
  // Letra com acento solto muda o tamanho e tiraria o nome do lugar.
  if (b.length !== cru.length) return nada();
  type Aberto = Omit<Lido, 'como' | 'nome' | 'ate'> & { ate: number; n: Nome; solto: boolean; desde: number };
  const abertos: Aberto[] = [], duvida: string[] = [];
  let modo: 'nada' | 'manda' | 'solto' | 'fora' = 'nada', manda = false, cursor = 0, recomeca = 0;
  const aberto = (): Aberto | undefined => { const x = abertos.at(-1); return x && x.ate < 0 ? x : undefined; };
  const fecha = (em: number): void => { const x = aberto(); if (x) x.ate = em; };
  const abre = (n: Nome, de: number, antes: number, solto: boolean, desde = n.de): void => {
    fecha(antes);
    abertos.push({ n, ini: n.ini, fim: n.fim, de, ate: -1, solto, desde });
    cursor = n.fim;
  };
  const ligas = [...b.matchAll(LIGA)].map((m) => ({ de: m.index, ate: m.index + m[0].length, com: /\bcom\b|junto/.test(m[0]), por: /\bpor\b/.test(m[0]), verbo: 0 }));
  const fortes = [...b.matchAll(VERBO)].map((m) => ({ de: m.index, ate: m.index + m[0].length, com: false, por: false, verbo: /^(?:inici|comec)/.test(m[0]) ? 2 : 1 }));
  const verbos = [...fortes, ...[...b.matchAll(VERBO_SOLTO)].map((m) => ({ de: m.index, ate: m.index + m[0].length, com: false, por: false, verbo: 3 })).filter((v) => {
    const n = nomeEm(b, v.ate, false);
    return n && !fortes.some((f) => f.de < v.ate && f.ate > v.de) && (n.sabe || n.tam) && (n.tam || n.qtd || em(COMO, b, n.fim)) && JEITO.test(b.slice(n.fim)) && !DE_OUTRO.test(b.slice(v.ate));
  })].sort((p, q) => p.de - q.de);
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

  const nova = (n: Nome): boolean => (n.sabe || MARCA_NOVA.test(b.slice(n.ini, n.fim).split(' ')[0]!)) && Boolean(em(APLICA, b, n.fim)) && DIZ_QUANDO.test(b.slice(n.fim));
  const rotulo = ROTULO.exec(b)![0];
  // "Receita: losartana": o que vem depois do nome da lista é para tomar.
  if (prova !== 'ordem' && /receita|prescricao|\brp\b/.test(rotulo)) prova = 'sim';
  const ini = rotulo.length + (prova === 'ordem' ? /^(?:[\s|,.:;-]+|(?:de|do|da|o|a|os|as|um|uma|uso de|com|remedio)(?=[\s|]))*/.exec(b.slice(ROTULO.exec(b)![0].length))![0].length : 0);
  if (em(FICA_FORA, b, ini)) modo = 'fora';
  else if (prova !== 'nao' && !verbos.some((v) => v.de === ini)) {
    const n = nomeEm(b, ini, prova === 'ordem');
    if (n && (prova === 'dose' ? (n.tam || n.peso || ((n.sabe || INSULINA.test(b.slice(n.ini))) && (em(COMO, b, n.fim) || em(JA_USA, b, n.fim))) || nova(n)) && JEITO.test(b.slice(n.fim)) : true)) {
      modo = 'solto';
      abre(n, n.de, ini, true);
    }
  }
  for (const x of [...ligas, ...verbos].sort((p, q) => p.de - q.de || q.verbo - p.verbo)) {
    if (x.de < cursor) continue;
    if (x.verbo) {
      const primeira = x.verbo === 3 || /^\w+o\b/.test(b.slice(x.de)), ligado = /(?:,|\be)\s*(?:(?:e|entao|hoje|agora|por isso)\s+)*$/.exec(b.slice(recomeca, x.de));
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
      // "Se não melhorar em 3 dias, iniciar amoxicilina": o "não" é do caso, e o caso vai junto para o papel.
      const caso = CASO.test(antes) && !abertos.length;
      if (pode || caso) {
        // A frase volta inteira só quando não há outro remédio antes dela.
        const daqui = abertos.length ? x.de : recomeca || ROTULO.exec(b)![0].length;
        abre(n, daqui, x.de, false, caso ? daqui : x.ate);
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
    if (em(OUTRA_DECISAO, b, x.ate) || em(SO_PEDIDO, b, x.ate)) {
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
    // "Novalgina 1 cp 6/6h, Allegra 180 1x/dia": nome, número e de quanto em quanto tempo é outro remédio.
    const outro = !x.com && !x.por && /^(?!(?:total|maximo|durante|depois|entao|ate)\b)[a-z-]{5,}\s\d{2,4}\s+(?:\d ?x|\d+ ?\/ ?\d|\d ?(?:cps?|caps?)\b)/.test(b.slice(x.ate));
    const n = nomeEm(b, x.ate, so || outro);
    if (!n || (x.com && !n.tam && !n.qtd && !em(COMO, b, n.fim)) || (NA_COMIDA.test(b.slice(n.ini, n.fim)) && !n.qtd)) continue;
    if (modo === 'fora') talvez(n);
    else abre(n, n.de, x.de, modo === 'solto');
  }
  fecha(b.length);
  const ruim = abertos.some((x) => {
    const j = b.slice(x.fim, x.ate).replace(JEITO_DE_TOMAR, ' ').replace(/\/ ?sem\b/g, ' ');
    return TIRA.test(j) || (x.solto && (NEGA.test(j) || RELATO.test(j)));
  });
  // "Losartana e AAS, suspender": não dá para saber se vale para um ou para todos. Nenhum entra, e a tela diz quais são.
  if (ruim) return { itens: [], duvida: abertos.length > 1 ? abertos.map((x) => cru.slice(x.ini, x.fim).trim()) : duvida, manda };
  return {
    itens: abertos.map(({ n, ini: i, fim, de, ate, desde }) => ({
      nome: [cru.slice(i, fim).trim().replace(/ (?:de [\d.,]+ ?[a-z]* )?para (?=\d)/i, ' '), n.mgAntes].filter(Boolean).join(' '),
      // "100 mg por dia": o tamanho é também o quanto, e a frase começa nele.
      como: limpo(cru.slice(desdeOnde(b, desde, i, n.qtd ? n.de : i) ?? (/^ (?:por|ao) dia\b|^ diari/.test(b.slice(fim)) ? i + /[\d.,]* ?[a-z%]*$/.exec(b.slice(i, fim))!.index : fim), ate)).replace(/^para (?=\d|mei[oa]\b|uma?\b|dois\b|duas\b)/i, ''),
      ini: i, fim, de, ate,
    })),
    duvida, manda,
  };
}

/* ---------- o que se viu e não virou item ---------- */
/** Um trecho que fala de remédio e não entrou na receita, com o que dá para adiantar se a pessoa quiser abrir um item. */
export interface NaoLido { trecho: string; nome: string; como: string; /** A frase inteira. */ frase: string }
/** Por que o nome aparece sem ser para tomar: já toma, parou, tem alergia, não quer, foi outro dia. */
const TEM_MOTIVO = /\b(?:muc|nao|sem|nem|nunca|nega\w*|suspen\w+|cancel\w+|interromp\w+|parar|paro|parou|retir\w+|evit\w*|contraindic\w+|dispens\w+|recus\w+|alergi\w*|em uso|faz uso|fazia uso|usa|usava|usou|toma|tomava|tomou|mant(?:er|enho|em|ido|ida)|(?<!uso )continu\w+(?!\s*(?:$|[,;.(]|e\b))|segue (?:com|em)|veio|trouxe|teve|recebeu|fez|ultim[oa]|anterior\w*|ja tem|pede|pediu|quer|perguntou|troc\w+|substitu\w+|discutid\w+|no lugar|solicit\w+|peco|encaminh\w+|se (?:nao|piorar|persist\w+)|caso|talvez|consider\w+|avali\w+|discut\w+|cogit\w+|pens\w+|administr\w+)\b/g;
/** "Troco X por Y": o X sai e o Y é para tomar. */
const PELO_OUTRO = /\b(?:troc|substitu)\w+\b[^,;.]*\b(?:por|para|pel[oa])\s+(?:[oa]\s+)?$/;
/** O que manda tomar, mesmo num verbo que a leitura não fecha sozinha. */
const MANDA_TOMAR = /(?<!\b(?:nao|nem|sem|parar de)\s(?:\w+\s)?)\b(?:receit\w+|prescr\w+|renov\w+|deix(?:o|ei|ar)|dou|passo|passar|libero|faco|entro com|aument\w+|reduz\w+|ajust\w+|inici\w+|comec\w+|associ\w+|acrescent\w+|orient\w+|recomend\w+|indic\w+|us(?:ar|e)|tom(?:ar|e)|aplic(?:ar|o|que)|ping(?:ar|ue)|inal(?:ar|e)|introduz\w+|altern\w+)\b/g;
const ATO_DE_USAR = /\b(?:us(?:ar|e)|tom(?:ar|e)|aplic(?:ar|o|que)|passar|ping(?:ar|ue)|inal(?:ar|e)|instilar)\b/;
const FORMA_DITA = /\b(?:pomada|creme|colirio|xarope|gotas|spray|comprimidos?|capsulas?|suspensao|pastilhas?)\b/;
const COM_DOSE = new RegExp(`\\d ?(?:${DOSE}|mg|mcg|amps?)\\b`);
const DIZ_QUANDO = new RegExp(`${QUER_TOMAR.source}|\\d ?x ?\\/? ?d\\b|dose unica|por semana|\\/ ?sem|\\bas \\d|\\bmanhas?\\b|\\bnoites?\\b|ao deitar|jejum|uso continuo|\\bse (?:dor|febre)|\\bvez(?:es)? (?:ao|por) dia|\\bem \\w+ horas|\\d ?ml\\b|(?:no|apos o|depois do) (?:almoco|jantar|cafe)`);
/** Até onde vai o assunto de cada nome. Vírgula separa: "não dou dipirona, libero ibuprofeno". */
const ultimo = (r: RegExp, t: string): number => { let p = -1; for (const m of t.matchAll(r)) p = m.index; return p; };
/**
 * A conta da frase inteira: todo nome de remédio que ela traz ou virou item, ou está em dúvida, ou tem um motivo escrito para
 * ficar fora, ou volta aqui. Quem já toma, parou ou tem alergia não é pendência.
 */
export function naoLidos(cru: string, l: Lida, prova: Prova, b = semAcento(cru)): NaoLido[] {
  if (b.length !== cru.length) return [];
  const coberto = (p: number): boolean => l.itens.some((x) => p >= x.de && p < x.ate);
  /** O texto sem o que já virou item: dele não se diz que faltou. */
  const livre = l.itens.reduce((t, x) => t.slice(0, x.de) + ' '.repeat(x.ate - x.de) + t.slice(x.ate), b);
  const duvida = l.duvida.map((x) => semAcento(x));
  const lista = prova === 'sim' || prova === 'ordem' || l.manda;
  const cortes = [0, ...[...b.matchAll(LIGA)].filter((m) => !/^\s*(?:com|por|junto)\b/.test(m[0])).map((m) => m.index + m[0].length), b.length];
  const r: { de: number; ate: number; nome: [number, number] | null }[] = [];
  let calado = false;
  for (let k = 0; k + 1 < cortes.length; k++) {
    let de = cortes[k]!;
    const ate = cortes[k + 1]!;
    if (k === 0) de += ROTULO.exec(b)![0].length;
    if (coberto(de) || de >= ate) continue;
    const parte = livre.slice(de, ate), antes = b.slice(0, de), ult = r.at(-1), gruda = ult && ult.ate === de;
    const nomes: Nome[] = [];
    // "Amoxi 875 12/12h": apelido que a lista não tem, com número e ritmo.
    const curto = APELIDO.test(parte) ? DIZ_QUANDO.test(parte) : new RegExp(`^\\s*[a-z]{4,}(?=${SEM_UNIDADE.source})`).test(parte) && QUER_TOMAR.test(parte);
    for (const m of parte.matchAll(/(?<![a-z0-9+-])[a-z]/g)) {
      const p = de + m.index;
      if (coberto(p) || (nomes.at(-1)?.fim ?? 0) > p) continue;
      const n = nomeEm(b, p, false);
      if (n && (n.sabe ? !NA_COMIDA.test(b.slice(n.ini, n.fim)) || n.tam : n.tam || n.peso || COM_DOSE.test(b.slice(n.fim, ate)))) nomes.push(n);
      else if (!n && curto && !nomes.length && !limpo(parte.slice(0, m.index))) { const l = nomeEm(b, p, true); if (l) nomes.push(l); }
    }
    const quando = DIZ_QUANDO.test(parte), dose = COM_DOSE.test(parte), ate0 = r.length;
    for (const n of nomes) {
      const ate2 = Math.min(nomes.find((x) => x.ini > n.ini)?.de ?? ate, ate), dele = b.slice(n.ini, ate2), atras = b.slice(0, n.ini);
      const manda = ultimo(MANDA_TOMAR, atras), porque = ultimo(TEM_MOTIVO, atras);
      if (PENSOU.test(atras) || (manda < 0 && DE_PARENTE.test(atras)) || (porque > manda && !PELO_OUTRO.test(atras)) || (TIRA.test(b.slice(n.fim, ate2).replace(JEITO_DE_TOMAR, ' ')) && !(lista && DIZ_QUANDO.test(dele))) || /\balergi/.test(dele)) continue;
      if (duvida.some((x) => semAcento(b.slice(n.ini, n.fim)).startsWith(x) || x.includes(b.slice(n.ini, n.fim)))) continue;
      // Nome solto numa conversa ("melhora com dipirona") não é receita. Com dose, com hora, numa lista ou depois de um verbo que manda, é.
      const sozinho = !limpo(b.slice(de, n.ini)) && !limpo(b.slice(n.fim, ate2));
      if (!(curto || lista || manda >= 0 || n.tam || n.peso || DIZ_QUANDO.test(dele) || COM_DOSE.test(dele) || (n.sabe && NUMERO_DITO.test(dele)) || (n.sabe && sozinho && cortes.length === 2))) continue;
      if (prova === 'nao' && manda < 0 && !/\b(?:por )?\d+ ?(?:dias?|d|semanas?)\b/.test(dele)) continue;
      r.push({ de: n.ini, ate: ate2, nome: [n.ini, n.fim] });
    }
    if (nomes.length) { calado = r.length === ate0 && !coberto(nomes[0]!.ini); continue; }
    // "A mãe deu dipirona ontem, 15 gotas": o resto é do que já ficou quieto.
    if (calado && dose) continue;
    if (gruda && (quando || dose) && !/^(?:retorn|volt|exame|solicit|peco|reavali)/.test(parte)) { ult.ate = ate; continue; }
    // Sem nome conhecido, mas com jeito de tomar: pomada, colírio, marca nova.
    const diz = (quando || dose) && (dose || FORMA_DITA.test(parte) || ATO_DE_USAR.test(parte) || lista || ultimo(MANDA_TOMAR, antes) >= 0);
    if (!diz || ultimo(TEM_MOTIVO, b.slice(0, ate)) > ultimo(MANDA_TOMAR, antes) || (prova === 'nao' && !/\bpor \d+ dias/.test(parte))) continue;
    const pal = [...parte.matchAll(/[a-z][a-z-]{2,}/g)].find((m) => !VAZIA.test(m[0]) && !MANDA_TOMAR_SO.test(m[0]));
    if (pal && (CUIDADO.test(pal[0]) || /^(?:medir|med[ei]|verific|afer|pes(?:ar|o)|dormi|comer|fum|beb|evacu|urin|crise|episod)/.test(pal[0]))) continue;
    if (!pal && !dose) continue;
    r.push({ de, ate, nome: pal ? [de + pal.index, de + pal.index + pal[0].length] : null });
  }
  for (const [de, ate] of nomesNovos(cru, livre, prova)) if (!r.some((x) => de < x.ate && ate > x.de) && !l.duvida.some((x) => x.includes(b.slice(de, ate)))) r.push({ de, ate, nome: [de, ate] });
  return r.map((x) => {
    const nome = x.nome ? cru.slice(...x.nome).trim() : '';
    return { frase: cru.trim(), trecho: limpo(cru.slice(x.de, x.ate)), nome: nome.replace(/ (?:de [\d.,]+ ?[a-z]* )?para (?=\d)/i, ' '), como: limpo(cru.slice(x.nome ? (desdeOnde(b, x.de, x.nome[0], x.nome[0]) ?? x.nome[1]) : x.de, x.ate)) };
  }).filter((x) => x.trecho);
}
/** A força ditada, sem a unidade. */
const NUMERO_DITO = /\s(?:dez|doze|quinze|vinte|trinta|quarenta|cinquenta|setenta|oitenta|cem|cento|duzentos|trezentos|quatrocentos|quinhentos|oitocentos|mil)\b/;
/** Remédio de outra pessoa. */
const DE_PARENTE = /^\s*(?:a |o |seu |sua )?(?:mae|pai|filh[oa]|irmao?|marido|espos[oa]|avo|ti[oa]|prim[oa]|vizinh[oa]|amig[oa])\b(?! (?:refere|relata|informa|diz|conta)\b)/;
/** Em que caso se toma, dito antes do verbo. */
const CASO = /^\s*(?:se|caso)\s(?!o paciente|a paciente)/;
/** Como se abrevia com pressa. Com o número logo depois, é remédio. */
const APELIDO = /^\s*(?:amoxi|cipro|cefa|azitro|levo|clinda|metro|sinva|losa|dexa|predni|ibu|dipi|hctz)\s+\d/;
const MANDA_TOMAR_SO = new RegExp(`^${MANDA_TOMAR.source}$`);
/** "Vou passar Lacrifilm", sem dose nem hora: o nome não está em lista nenhuma. O verbo também serve para outra coisa ("passo o caso"), e por isso só vale o nome em maiúscula, como se escreve marca. "Prescrevo Lacrifilm" já é item. */
const DA_O_QUE = /\b(?:receita d[eo]|receitad[oa]|prescrit[oa]|pass(?:o|ar)|deixo|deixar|libero|dou|entro com|inici(?:o|ar)|introduzo|associ(?:o|ar)|acrescent(?:o|ar)|usar|aplicar|pingar)(?=(\s*:?\s+(?:(?:[oa]s?|uma?|uso de)\s+)?)([a-z][a-z-]{3,}))/g;
const TAMBEM = /(?:\s*[,+;]\s*|\s+(?:e|mais)\s+)([a-z][a-z-]{3,})/y;
function nomesNovos(cru: string, livre: string, prova: Prova): [number, number][] {
  const r: [number, number][] = [], serve = (p: string): boolean => !VAZIA.test(p) && !CUIDADO.test(p) && !MANDA_TOMAR_SO.test(p) && !/^(?:mesm|conform|igual|alta|nada)/.test(p), maiuscula = (i: number): boolean => /\p{Lu}/u.test(cru[i]!);
  const poe = (i: number, p: string): void => {
    for (let q = p, de = i; ; ) {
      r.push([de, de + q.length]);
      TAMBEM.lastIndex = de + q.length;
      const m = TAMBEM.exec(livre);
      if (!m || !serve(m[1]!) || !maiuscula(TAMBEM.lastIndex - m[1]!.length)) return;
      q = m[1]!;
      de = TAMBEM.lastIndex - q.length;
    }
  };
  for (const m of livre.matchAll(DA_O_QUE)) {
    const p = m[2]!, i = m.index + m[0].length + m[1]!.length;
    if (!serve(p) || !maiuscula(i) || /^\s+(?:para|ao|a) (?:[oa] )?(?:dra?|colega|outr)/.test(livre.slice(i + p.length)) || ultimo(TEM_MOTIVO, livre.slice(0, m.index).split(/[,;]/).at(-1)!) >= 0) continue;
    poe(i, p);
  }
  // Embaixo de "Receita:", a linha que é só um nome.
  const so = /^\s*(?:[-\u2013•*·]|\d{1,2} ?[.)])?\s*([a-z][a-z-]{3,})(?:\s+[a-z][a-z-]*)?\s*$/.exec(livre);
  if (prova === 'sim' && !r.length && so && serve(so[1]!) && !TIRA.test(livre)) poe(livre.indexOf(so[1]!), so[1]!);
  return r;
}
/** Há aqui um remédio que a lista conhece? */
export const citaRemedio = (b: string): boolean => [...b.matchAll(/(?<![a-z0-9+-])[a-z]/g)].some((m) => { const n = nomeEm(b, m.index, false); return Boolean(n?.sabe && !NA_COMIDA.test(b.slice(n.ini, n.fim))); });
