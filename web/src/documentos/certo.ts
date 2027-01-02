/**
 * O que se confere antes de emitir: hora do relógio, saída depois da chegada, dias de 1 em diante, dia do calendário e
 * CPF com os números certos. Vale pelo nome do campo, em todo modelo. Campo livre não se confere, e palavra num campo de
 * data ou de hora passa: "a combinar" é resposta. Quem manda é o servidor, em `documentos/src/certo.rs`: mudou lá, mude aqui.
 */
import { semAcento } from '../nucleo/texto';
import { cpfCerto } from '../recibos/regra';
import { chave, pedacos } from './texto';

const MESES = ['janeiro', 'fevereiro', 'marco', 'abril', 'maio', 'junho', 'julho', 'agosto', 'setembro', 'outubro', 'novembro', 'dezembro'];
const NUMEROS = 'um|uma|dois|duas|tres|quatro|cinco|seis|sete|oito|nove|dez|onze|doze|treze|quatorze|catorze|quinze|dezesseis|dezessete|dezoito|dezenove|vinte|trinta|quarenta|sessenta|noventa|cento';
const AFASTA = ['dias de afastamento', 'dias de repouso', 'dias de licenca', 'dias de dispensa', 'dias de atestado', 'quantidade de dias', 'numero de dias'];
const liso = (v: string): string => semAcento(v.trim());

/** "08:30", "8h30", "8h", "às 8": minutos desde a meia-noite. */
function hora(v: string): number | null {
  const m = /^(?:as )?\s*(\d{1,2})\s*(?:h|hs|horas?|[:h]\s*(\d{2})\s*(?:h|hs|m|min)?)?$/.exec(liso(v));
  const h = Number(m?.[1]), min = Number(m?.[2] ?? 0);
  return m && h < 24 && min < 60 ? h * 60 + min : null;
}
/** Sem o ano, 29 de fevereiro pode ser. */
const existe = (d: number, m: number, a = '2024'): boolean => {
  const ano = a.length === 2 ? 2000 + +a : +a;
  if (ano < 1900 || ano > 2100) return false;
  const q = new Date(Date.UTC(ano, m - 1, d));
  return q.getUTCMonth() === m - 1 && q.getUTCDate() === d;
};
/** O primeiro dia escrito que não está no calendário. */
function diaImpossivel(v: string): string | null {
  const t = liso(v);
  for (const [p] of t.matchAll(/\d[\d/.-]*\d/g)) {
    const m = /^(\d{4})([/.-])(\d{1,2})\2(\d{1,2})$/.exec(p);
    const n = /^(\d{1,2})([/.-])(\d{1,2})\2(\d{4}|\d{2})$/.exec(p);
    const mes = /^(\d{1,2})\/(\d{4})$/.exec(p);
    const curto = /^(\d{1,2})\/(\d{1,2})$/.exec(p);
    const certo = m ? existe(+m[4]!, +m[3]!, m[1]) : n ? existe(+n[1]!, +n[3]!, n[4]) : mes ? existe(1, +mes[1]!, mes[2]) : curto ? existe(+curto[1]!, +curto[2]!) : true;
    if (!certo) return p;
  }
  for (const m of t.matchAll(/\b(\d{1,2}) de ([a-z]+)(?: de (\d{2,4}))?/g)) {
    const mes = MESES.indexOf(m[2]!) + 1;
    if (mes && !existe(+m[1]!, mes, m[3])) return `${m[1]} de ${m[2]}`;
  }
  return null;
}
const HORA = (v: string): string => `“${v.trim()}” não é uma hora. Escreva como 08:30.`;

/** O que há de errado na resposta de um campo, numa frase. */
export function errado(campo: string, valor: string): string {
  const c = chave(campo), v = liso(valor), w = c.split(' ');
  if (!v) return '';
  if (c === 'hora de chegada' || c === 'hora de saida') return hora(v) === null ? HORA(valor) : '';
  if ((w.includes('hora') || w.includes('horario')) && [...v.matchAll(/(?<![\d:h])(\d{1,2})[:h](\d{2})(?![\d:h])/g)].some((m) => +m[1]! > 23 || +m[2]! > 59)) return HORA(valor);
  if (AFASTA.includes(c)) {
    const n = /^(\d+)(?![.,]\d)(?!\d)/.exec(v);
    return (n ? +n[1]! >= 1 && +n[1]! <= 365 : new RegExp(`^(?:${NUMEROS})(?: |$)`).test(v)) ? '' : 'Escreva quantos dias, de 1 em diante.';
  }
  if (/^(?:dias|quantidade de|numero de) /.test(c) && /^(?:-\s*\d|0+(?: |$))/.test(v)) return 'Escreva de 1 em diante.';
  if (['data', 'datas', 'dia', 'nascimento', 'validade', 'vencimento'].some((x) => w.includes(x))) {
    const d = diaImpossivel(v);
    if (d) return `O dia ${d} não existe.`;
  }
  // Quem não tem CPF escreve isso: "não tem", "sem CPF".
  if (w[0] === 'cpf' && !(/^(?:nao|sem)/.test(v) && !/\d/.test(v)) && !cpfCerto(v)) return 'Confira os números do CPF.';
  return '';
}
/**
 * As horas que se oferecem num toque. Chegada é a que a recepção marcou, ou a do horário. Saída é a do fim do atendimento,
 * ou agora, e só depois da chegada: as duas nunca oferecem a mesma hora. Sem horário de hoje, a chegada a pessoa diz.
 */
export function horasDe(campo: string, o: { visita: { chegou?: string | null; marcado: string; terminou?: string | null } | null; chegada: string; saida: string; agora: string; /** O papel só pergunta uma das horas. */ so?: boolean }): string[] {
  const m = (v: string): number => hora(v) ?? -1;
  const unicas = (v: (string | null | undefined)[]): string[] => [...new Set(v.filter((x): x is string => Boolean(x)))];
  if (chave(campo) === 'hora de chegada') {
    const v = unicas(o.visita ? [o.visita.chegou, o.visita.marcado] : o.so ? [o.agora] : []);
    return v.filter((x) => m(x) <= m(o.agora) && (!o.saida.trim() || m(x) < m(o.saida)));
  }
  const piso = o.chegada.trim() ? m(o.chegada) : o.visita ? m(o.visita.chegou ?? o.visita.marcado) : -1;
  return unicas([o.visita?.terminou, o.agora]).filter((x) => m(x) > piso);
}
/** O que não pode ir para o papel, por campo. `valor` diz o que está em cada um agora. */
export function errados(base: string, valor: (campo: string) => string): Record<string, string> {
  const r: Record<string, string> = {};
  const campos = pedacos(base).flatMap((p) => ('campo' in p ? [p.campo] : []));
  for (const c of campos) {
    const e = errado(c, valor(c));
    if (e) r[chave(c)] = e;
  }
  const h = (c: string): number | null => { const x = campos.find((y) => chave(y) === c); return x ? hora(valor(x)) : null; };
  const a = h('hora de chegada'), b = h('hora de saida');
  if (a !== null && b !== null && b <= a) r['hora de saida'] = 'A saída precisa ser depois da chegada.';
  return r;
}
