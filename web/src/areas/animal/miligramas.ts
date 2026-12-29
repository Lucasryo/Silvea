import { leNumero } from '../numero';

/** "1.000", "12.500": ponto seguido de três algarismos é milhar. "0.125" não: ninguém escreve milhar começando em zero. */
const MILHAR = /^[1-9]\d{0,2}(?:\.\d{3})+$/;

/**
 * Miligramas como está na caixa do remédio, onde "1.000" é mil. Só vale aqui: no peso e na dose por quilo, o ponto continua
 * sendo o de quem digita no teclado numérico, e é `leNumero` que lê.
 */
export function leMg(t: string): number | null {
  const s = t.trim().replace(/\s/g, '');
  return MILHAR.test(s) ? Number(s.replace(/\./g, '')) : leNumero(s);
}

/** O número de um pedaço do nome: "Mesalazina 1.200 mg" é 1.200, "100 mg/ml" é 100. Na dúvida fica vazio. */
function numero(t: string, liquido: boolean): string {
  const m = (liquido ? /(?:^|[^\d.,])(\d[\d.,]*)\s*mg\s*\/\s*ml\b/i : /(?:^|[^\d.,])(\d[\d.,]*)\s*mg\b(?!\s*\/)/i).exec(t);
  // "1 200 mg", com espaço, pode ser mil e duzentos ou duzentos.
  if (!m || (/^\d{3}$/.test(m[1]!) && /\d $/.test(t.slice(0, m.index + m[0].indexOf(m[1]!))))) return '';
  return leMg(m[1]!) ? m[1]! : '';
}

/** Um princípio do remédio e o número dele. O nome fica vazio quando o texto não diz de quem é o número. */
export interface Principio { nome: string; mg: string }

const FORCA = /\d[\d.,]*\s*(?:mg|mcg|µg|g|ui)\b/i;
/** "875+125 mg", "500/125 mg": uma unidade só para vários números. */
const JUNTOS = /(\d[\d.,]*(?:\s*[+/]\s*\d[\d.,]*)+)\s*((?:mg|mcg|µg|g|ui)\b(?:\s*\/\s*ml\b)?)/gi;
const limpa = (t: string): string => {
  const s = t.replace(/^[\s(,:-]+|[\s(,:-]+$/g, '');
  return s.charAt(0).toUpperCase() + s.slice(1);
};
const nomes = (t: string, por: RegExp): string[] => t.split(por).map(limpa).filter(Boolean);

/**
 * Nome escrito à mão, sem "+": "Amoxicilina 500 mg e clavulanato 125 mg", "500 mg/125 mg". Com dois ou mais números de força,
 * o número não tem dono certo, então a pessoa escolhe. O dono só vem quando o texto antes do número é um nome só.
 */
function porForca(t: string, liquido: boolean): Principio[] | null {
  const todos = [...t.matchAll(/(\d[\d.,]*)\s*(mg|mcg|µg|g|ui)\b(\s*\/\s*ml\b)?/gi)];
  if (todos.length < 2) return null;
  let fim = 0;
  const lista: Principio[] = [];
  for (const m of todos) {
    const antes = t.slice(fim, m.index).replace(/^[\s,+/]+|\s+(?:com|e)\s*$/gi, '').replace(/^(?:com|e)\s+/i, '');
    fim = m.index! + m[0].length;
    const vale = m[2]!.toLowerCase() === 'mg' && !!m[3] === liquido && leMg(m[1]!);
    const espaco = /^\d{3}$/.test(m[1]!) && /\d $/.test(t.slice(0, m.index));
    if (vale && !espaco) lista.push({ nome: /[/+,]|\s(?:com|e)\s/i.test(antes) ? '' : limpa(antes), mg: m[1]! });
  }
  return lista.length ? lista : null;
}

/**
 * Remédio com mais de um princípio: os números do nome, cada um com o seu princípio, na ordem em que estão escritos.
 * Nulo é remédio de um princípio só. Quem escolhe de qual é a dose é a pessoa: aqui nada é somado nem escolhido.
 */
export function principios(remedio: string, liquido: boolean): Principio[] | null {
  const t = remedio.replace(JUNTOS, (_, ns: string, un: string) => ns.split(/\s*[+/]\s*/).map((n) => `${n} ${un}`).join(' + '));
  const partes = t.split('+');
  const forcas = partes.filter((p) => FORCA.test(p));
  const antes = t.slice(0, FORCA.exec(t)?.index ?? t.length);
  if (partes.length < 2 && nomes(antes, /\s(?:com|e)\s/i).length < 2) return porForca(t, liquido);
  // "Amoxicilina 500 mg + clavulanato 125 mg": cada número já vem com o nome dele.
  const donos = forcas.map((p) => limpa(p.slice(0, FORCA.exec(p)!.index)));
  const solto = FORCA.test(partes[0]!) && donos.every((d) => d && nomes(d, /\s(?:com|e)\s/i).length === 1);
  // "Amoxicilina com clavulanato 500 mg + 125 mg": os nomes vêm antes. Só valem se são tantos quantos os números.
  const de = solto ? donos : [/\s*\+\s*|\s*,\s*|\scom\s/i, /\s*\+\s*|\s*,\s*|\s(?:com|e)\s/i].map((r) => nomes(antes, r)).find((n) => n.length === forcas.length);
  return forcas.map((p, i) => ({ nome: de?.[i] ?? '', mg: numero(p, liquido) })).filter((p) => p.mg);
}

/** O número que entra sozinho na conta. Com mais de um princípio fica vazio, e a pessoa diz de qual é a dose. */
export const doNome = (remedio: string, liquido: boolean): string => (principios(remedio, liquido) ? '' : numero(remedio, liquido));
