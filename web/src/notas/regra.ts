import { cep, cnpj } from '../cadastro/campos';
import { cpf } from '../pacientes/diz';
import { plural } from '../nucleo/texto';
import type { Dia, Id } from '../nucleo/tipos';
import { cpfCerto } from '../recibos/regra';
import type { Classe, Config, Falta, Nota, Onde, PorFazer, Respostas, Situacao, Tomador } from './tipos';

export const SITUACAO: Record<Situacao, { t: string; tom: '' | 'feito' | 'atencao' | 'critico' }> = {
  rascunho: { t: 'Para conferir', tom: '' },
  na_fila: { t: 'Na fila', tom: 'atencao' },
  emitida: { t: 'Emitida', tom: 'feito' },
  recusada: { t: 'Recusada', tom: 'critico' },
  cancelada: { t: 'Cancelada', tom: '' },
  substituida: { t: 'Trocada', tom: '' },
};
/** Cancelada sem nunca ter saído é só um rascunho que alguém descartou. */
export const estadoDe = (n: Pick<Nota, 'situacao' | 'numero_nfse'>): { t: string; tom: string } => (n.situacao === 'cancelada' && !n.numero_nfse ? { t: 'Descartada', tom: '' } : SITUACAO[n.situacao]);
export const nomeDa = (n: Pick<Nota, 'situacao' | 'numero_nfse' | 'numero' | 'serie'>): string => (n.numero_nfse ? `Nota ${n.numero_nfse}` : n.numero ? `Nota ${n.numero}, série ${n.serie}` : 'Nota sem número');
export const editavel = (n: Pick<Nota, 'situacao'>): boolean => n.situacao === 'rascunho' || n.situacao === 'recusada';

export const documento = (d: string): string => (d.length > 11 ? cnpj(d) : cpf(d));
export function cnpjCerto(t: string): boolean {
  const n = t.toUpperCase().replace(/[^0-9A-Z]/g, '');
  if (!/^[0-9A-Z]{12}\d{2}$/.test(n) || /^(.)\1+$/.test(n)) return false;
  // Letra vale o código dela menos 48: é assim que o CNPJ com letras confere.
  const d = (ate: number): number => {
    let s = 0;
    for (let i = ate - 1, p = 2; i >= 0; i--, p = p === 9 ? 2 : p + 1) s += (n.charCodeAt(i) - 48) * p;
    return s % 11 < 2 ? 0 : 11 - (s % 11);
  };
  return d(12) === Number(n[12]) && d(13) === Number(n[13]);
}
const soLetras = (t: string): string => t.replace(/[^0-9a-z]/gi, '');
export const ehEmpresa = (d: string): boolean => soLetras(d).length > 11;
export const documentoCerto = (d: string): boolean => (ehEmpresa(d) ? cnpjCerto(d) : cpfCerto(d));
export const lugarFalado = (t: Tomador): string => (t.endereco ? `${t.endereco.rua}, ${t.endereco.numero}${t.endereco.complemento ? `, ${t.endereco.complemento}` : ''}, ${t.endereco.bairro}, CEP ${cep(t.endereco.cep)}` : '');

const UF: Record<string, string> = { 11: 'RO', 12: 'AC', 13: 'AM', 14: 'RR', 15: 'PA', 16: 'AP', 17: 'TO', 21: 'MA', 22: 'PI', 23: 'CE', 24: 'RN', 25: 'PB', 26: 'PE', 27: 'AL', 28: 'SE', 29: 'BA', 31: 'MG', 32: 'ES', 33: 'RJ', 35: 'SP', 41: 'PR', 42: 'SC', 43: 'RS', 50: 'MS', 51: 'MT', 52: 'GO', 53: 'DF' };
/** Os dois primeiros números do código do IBGE dizem o estado. */
export const ufDo = (ibge: string): string => UF[ibge.slice(0, 2)] ?? '';

/** O que impede de emitir agora. Sem o envio ligado, a nota ainda ganha número e espera na fila. */
export const trava = (f: Falta[]): Falta[] => f.filter((x) => x.o_que !== 'emissor' && (x.o_que !== 'certificado' || !f.some((y) => y.o_que === 'emissor')));

/** Uma nota por pessoa, até 50 pagamentos em cada. Quem está sem CPF fica de fora, e volta contado. */
export function porPessoa(l: PorFazer[]): { notas: { paciente: string; ids: Id[]; valor: number }[]; semCpf: PorFazer[] } {
  const m = new Map<string, { paciente: string; ids: Id[]; valor: number }>();
  const semCpf: PorFazer[] = [];
  for (const p of l) {
    if (p.falta_cpf || !p.paciente_id) {
      semCpf.push(p);
      continue;
    }
    // Pagamentos de anos diferentes não cabem na mesma nota.
    const base = `${p.paciente_id} ${p.dia.slice(0, 4)}`;
    let i = 0;
    while ((m.get(`${base} ${i}`)?.ids.length ?? 0) >= 50) i++;
    const n = m.get(`${base} ${i}`) ?? { paciente: p.paciente ?? '', ids: [], valor: 0 };
    n.ids.push(p.id);
    n.valor += p.valor;
    m.set(`${base} ${i}`, n);
  }
  return { notas: [...m.values()], semCpf };
}

/** `6,5` vira 650, em centésimos de por cento. Vazio é zero, e o que não é número é `null`. */
export function centesimos(t: string): number | null {
  const v = t.trim().replace('%', '').trim();
  if (!v) return 0;
  if (!/^\d{1,2}([.,]\d{1,2})?$/.test(v)) return null;
  return Math.round(Number(v.replace(',', '.')) * 100);
}
export const porcento = (n: number | null): string => (n ? String(n / 100).replace('.', ',') : '');

export const CANCELA = [{ v: '1', t: 'Saiu com erro' }, { v: '2', t: 'O serviço não foi feito' }, { v: '9', t: 'Outro motivo' }];
export const TROCA = [
  { v: '99', t: 'Dado errado na nota' },
  { v: '05', t: 'Quem recebeu recusou' },
  { v: '02', t: 'A clínica entrou no Simples' },
  { v: '01', t: 'A clínica saiu do Simples' },
  { v: '03', t: 'Faltou a imunidade ou isenção' },
  { v: '04', t: 'Não era imune ou isenta' },
];

export const ONDE: Record<Onde, string> = { clinica: 'Na clínica', fora: 'Fora da clínica', distancia: 'À distância' };
/** Desde que dia de serviço a nota desta clínica leva IBS e CBS. */
export const desdeQuando = (c: Pick<Config, 'simples' | 'ibscbs_regular'>, d: Respostas['ibscbs']): Dia => (c.simples === 'nao' || (c.simples === 'me_epp' && c.ibscbs_regular) ? d.regular : d.simples);
export const classeDe = (r: Pick<Respostas, 'servicos'> | null, servico: string | undefined, nbs: string | null | undefined, classe: string | null | undefined): Classe | undefined =>
  r?.servicos.find((s) => s.codigo === servico)?.classes.find((c) => c.nbs === nbs && c.classe === classe);

/** O dinheiro que entrou no CPF de quem atendeu não pede nota. */
export const dizNoCpf = (n: number): string => `${plural(n, 'pagamento entrou', 'pagamentos entraram')} no CPF de quem atendeu, e ${n === 1 ? 'o papel dele' : 'o papel deles'} é o recibo.`;
