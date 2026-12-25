import type { Centavos, Id, Instante } from '../nucleo/tipos';
import type { Forma } from '../dinheiro/tipos';

export type TipoChave = 'cnpj' | 'cpf' | 'telefone' | 'email' | 'aleatoria';
export const TIPOS: { v: TipoChave; t: string }[] = [
  { v: 'cnpj', t: 'CNPJ' }, { v: 'telefone', t: 'Celular' }, { v: 'email', t: 'E-mail' }, { v: 'cpf', t: 'CPF' }, { v: 'aleatoria', t: 'Aleatória' },
];
export interface ChavePix { tipo: TipoChave; chave: string; nome: string; cidade: string; versao: number }
export interface CodigoPix { codigo: string; qr: { lado: number; traco: string }; valor: Centavos; nome: string; marca: string }

export interface Aberta { id: Id; descricao: string; valor: Centavos; vence_em: string; atrasado: boolean; parcela: number | null; parcelas: number | null; versao: number; daqui: boolean }
export interface Recebida { id: Id; descricao: string; valor: Centavos; forma: Forma | null; quando: Instante; /** Quanto já voltou para quem pagou. */ devolvido: Centavos; /** Entrou por este horário, e não por outro do mesmo dia. */ daqui: boolean }
export interface Balcao {
  paciente: { id: Id; nome: string };
  tipo: string;
  convenio: string | null;
  tem_pix: boolean;
  preco: Centavos | null;
  /** Um pacote de sessões cobre esta visita: o preço da tabela não se cobra de novo. */
  no_pacote?: boolean;
  abertas: Aberta[];
  recebidas: Recebida[];
  feitos: { id: Id; nome: string; valor: Centavos }[];
}

/** O que dá para receber, na ordem em que a recepção resolveria: o de hoje, depois o que ficou para trás. */
export type Conta = { k: string; nome: string; diz: string; valor: Centavos; aberta?: Aberta; feitos?: Id[] };
export function contas(b: Balcao): Conta[] {
  const r: Conta[] = b.abertas.map((a) => ({ k: a.id, nome: a.descricao, diz: [a.parcelas && a.parcelas > 1 ? `parcela ${a.parcela} de ${a.parcelas}` : '', a.atrasado ? 'venceu' : ''].filter(Boolean).join(', '), valor: a.valor, aberta: a }));
  const feito = b.feitos.reduce((s, f) => s + f.valor, 0);
  if (feito) r.unshift({ k: 'feitos', nome: b.feitos.map((f) => f.nome).join(', '), diz: 'feito nesta visita', valor: feito, feitos: b.feitos.map((f) => f.id) });
  // O preço do tipo só vale enquanto ninguém lançou nada deste horário.
  else if (b.preco && !b.convenio) r.unshift({ k: 'preco', nome: b.tipo, diz: 'preço da tabela', valor: b.preco });
  return r;
}

/** CPF e celular têm 11 números: a conta do CPF desempata. */
function ehCpf(n: string): boolean {
  if (/^(\d)\1+$/.test(n)) return false;
  const d = (ate: number): number => {
    let s = 0;
    for (let i = 0; i < ate; i++) s += Number(n[i]) * (ate + 1 - i);
    return ((s * 10) % 11) % 10;
  };
  return d(9) === Number(n[9]) && d(10) === Number(n[10]);
}
/** O tipo da chave pelo jeito dela. A pessoa cola, e só corrige se a gente errar. */
export function adivinha(t: string): TipoChave | null {
  const v = t.trim();
  if (v.includes('@')) return 'email';
  if (/^[\da-f]{8}-?([\da-f]{4}-?){3}[\da-f]{12}$/i.test(v)) return 'aleatoria';
  if (v.startsWith('+')) return 'telefone';
  const n = v.replace(/\D/g, '');
  if (n.length === 14 || (/[a-z]/i.test(v) && v.replace(/[^\da-z]/gi, '').length === 14)) return 'cnpj';
  if (n.length === 11) return ehCpf(n) && !/\(/.test(v) ? 'cpf' : 'telefone';
  return n.length === 10 || n.length === 13 ? 'telefone' : null;
}
/** O que entrou por esta visita e ainda está na clínica. */
export const ficou = (b: Balcao): Recebida[] => b.recebidas.filter((r) => r.daqui && r.valor > r.devolvido);

/** Dinheiro vivo: quanto volta. */
export const troco = (valor: Centavos, veio: Centavos | null): Centavos | null => (veio !== null && veio > valor ? veio - valor : null);
