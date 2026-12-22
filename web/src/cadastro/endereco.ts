import { semAcento } from '../nucleo/texto';

/**
 * Lê um endereço escrito de uma vez só, do jeito que a pessoa fala ou cola: "Rua das Acácias 120 ap 4, Centro, São Paulo SP, 01310-100".
 * É por regras, sem adivinhar: o que não reconhece fica em branco, e a tela mostra cada parte para conferir.
 */
export interface Endereco { rua?: string; numero?: string; complemento?: string; bairro?: string; cidade?: string; uf?: string; cep?: string }
const UFS = 'AC AL AP AM BA CE DF ES GO MA MT MS MG PA PB PR PE PI RJ RN RS RO RR SC SP SE TO'.split(' ');
const ESTADOS: Record<string, string> = { 'sao paulo': 'SP', 'rio de janeiro': 'RJ', 'minas gerais': 'MG', 'espirito santo': 'ES', parana: 'PR', 'santa catarina': 'SC', 'rio grande do sul': 'RS', bahia: 'BA', pernambuco: 'PE', ceara: 'CE', goias: 'GO', 'distrito federal': 'DF' };
const COMPLEMENTO = /^(ap(to|artamento)?\.?|bl(oco)?\.?|casa|sala|sl\.?|conj(unto)?\.?|cj\.?|fundos|andar|torre|lote|quadra|loja|edif[ií]cio|ed\.?)(\s|\d|$)/i;
const DENTRO = /\s+((?:ap(?:to|artamento)?|bl(?:oco)?|casa|sala|sl|conj(?:unto)?|cj|fundos|torre|loja)\.?\s*\S*(?:\s+(?:bl(?:oco)?|torre)\.?\s*\S+)?)$/i;
const limpa = (t: string): string => t.replace(/^[\s,;.-]+|[\s,;-]+$/g, '').replace(/\s+/g, ' ');

export function leEndereco(texto: string): Endereco {
  const e: Endereco = {};
  let t = ` ${texto.replace(/\n+/g, ', ')} `;
  const c = /(?:\bcep\b[:\s]*)?\b(\d{2})\.?(\d{3})-?(\d{3})\b/i.exec(t);
  if (c) {
    e.cep = c[1]! + c[2] + c[3];
    t = t.replace(c[0], ' , ');
  }
  // O estado: a sigla no fim de um pedaço, depois de barra, hífen ou espaço.
  const partes = t.split(/[,;]|\s-\s|\s–\s/).map(limpa).filter(Boolean);
  for (let i = partes.length - 1; i > 0 || (i === 0 && partes.length === 1); i--) {
    const p = partes[i]!;
    const s = /(?:^|[\s/-])([A-Za-z]{2})$/.exec(p);
    const junto = s && UFS.includes(s[1]!.toUpperCase()) && (s[1] === s[1]!.toUpperCase() || /[/-]/.test(s[0][0]!) || p.length === 2);
    if (junto) {
      e.uf = s[1]!.toUpperCase();
      const antes = limpa(p.slice(0, s.index));
      if (antes) partes[i] = antes;
      else partes.splice(i, 1);
      break;
    }
    if (i === partes.length - 1 && partes.length > 3 && ESTADOS[semAcento(p)] && i > 1) {
      e.uf = ESTADOS[semAcento(p)]!;
      partes.splice(i, 1);
      break;
    }
  }
  const primeira = partes.shift();
  if (!primeira) return e;
  let rua = primeira;
  const dentro = DENTRO.exec(rua);
  if (dentro && /\d/.test(rua.slice(0, dentro.index))) {
    e.complemento = limpa(dentro[1]!);
    rua = rua.slice(0, dentro.index);
  }
  const n = /^(.*?\D)\s*(?:n[º°.o]*\s*)?(\d+\s?[A-Za-z]?|s\/?n)$/i.exec(rua);
  // "Rua 7" é nome de rua, não número da casa, quando o número vem logo depois.
  const seguinte = partes[0] && /^(?:n[º°.o]*\s*)?(\d+\s?[A-Za-z]?|s\/?n)(?=\s|$)/i.exec(partes[0]);
  if (seguinte) {
    e.numero = limpa(seguinte[1]!);
    const resto = limpa(partes[0]!.slice(seguinte[0].length));
    if (resto) partes[0] = resto;
    else partes.shift();
  } else if (n && limpa(n[1]!).split(' ').length > 1) {
    rua = n[1]!;
    e.numero = limpa(n[2]!);
  }
  e.rua = limpa(rua);
  const i = partes.findIndex((p) => COMPLEMENTO.test(p));
  if (i >= 0) e.complemento = [e.complemento, ...partes.splice(i, 1)].filter(Boolean).join(', ');
  // Sobrou uma parte só: com estado é cidade, sem estado é bairro.
  if (partes.length === 1 && !e.uf) e.bairro = partes[0]!;
  else if (partes.length) {
    e.cidade = partes.pop()!;
    if (partes.length) e.bairro = partes.join(', ');
  }
  if (e.numero && /^s\/?n$/i.test(e.numero)) e.numero = 'S/N';
  return e;
}
