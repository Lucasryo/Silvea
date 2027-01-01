import { pal } from '../areas/palavras.svelte';
import { cpf, telefone } from '../pacientes/diz';

/** Um campo das fichas, como o servidor o conhece em `cadastro/src/fichas.rs`. */
export interface Def {
  id: string;
  nome: string;
  tipo?: 'text' | 'tel' | 'date' | 'email' | 'opcao' | 'longo';
  maximo?: number;
  arruma?: (t: string) => string;
  /** Para `opcao`: o que o servidor guarda e o que a pessoa lê. */
  opcoes?: { v: string; t: string }[];
  /** Uma palavra de ajuda embaixo. */
  dica?: string;
  /** Ocupa a linha inteira. Sem isso, dois curtos dividem a linha. */
  largo?: boolean;
  completa?: string;
}
export type Valores = Record<string, unknown>;
export interface FichaBase extends Valores {
  versao: number;
  faltam: Record<string, string[]>;
}

export const cep = (t: string): string => t.replace(/\D/g, '').slice(0, 8).replace(/^(\d{5})(\d)/, '$1-$2');
export const maiuscula = (t: string): string => t.toUpperCase();
const numeros = (n: number) => (t: string): string => t.replace(/\D/g, '').slice(0, n);
export function cnpj(t: string): string {
  const n = t.toUpperCase().replace(/[^0-9A-Z]/g, '').slice(0, 14);
  return n.replace(/^(.{2})(.)/, '$1.$2').replace(/^(.{6})(.)/, '$1.$2').replace(/^(.{10})(.)/, '$1/$2').replace(/^(.{15})(.)/, '$1-$2');
}
/** Um campo para os dois: até onze números é CPF, passou disso ou tem letra é CNPJ. */
export const cnpjOuCpf = (t: string): string => (/^\d{0,11}$/.test(t.replace(/[^0-9A-Z]/gi, '')) ? cpf(t) : cnpj(t));

const LUGAR: Def[] = [
  { id: 'rua', nome: 'Rua', maximo: 160, largo: true, completa: 'address-line1' },
  { id: 'numero', nome: 'Número', maximo: 20 },
  { id: 'complemento', nome: 'Complemento', maximo: 80 },
  { id: 'bairro', nome: 'Bairro', maximo: 80 },
  { id: 'cep', nome: 'CEP', tipo: 'tel', maximo: 9, arruma: cep },
  { id: 'cidade', nome: 'Cidade', maximo: 80 },
  { id: 'uf', nome: 'Estado', maximo: 2, arruma: maiuscula },
];
const IBGE: Def = { id: 'ibge', nome: 'Código do município', tipo: 'tel', maximo: 7, arruma: numeros(7) };

/** A ficha do paciente em blocos do tamanho de uma pergunta de balcão. */
export type Bloco = 'endereco' | 'emergencia' | 'responsavel' | 'pessoa' | 'conheceu' | 'recado';
export const BLOCOS: Record<Bloco, { nome: string; pergunta: string; campos: Def[] }> = {
  endereco: { nome: 'Endereço', pergunta: 'Onde mora?', campos: [...LUGAR, IBGE] },
  emergencia: {
    nome: 'Contato de emergência',
    pergunta: 'Para quem ligar numa emergência?',
    campos: [
      { id: 'emergencia_nome', nome: 'Nome', maximo: 160, largo: true },
      { id: 'emergencia_parentesco', nome: 'É o quê da pessoa', maximo: 40 },
      { id: 'emergencia_telefone', nome: 'Telefone', tipo: 'tel', maximo: 21, arruma: telefone },
    ],
  },
  responsavel: {
    nome: 'Responsável',
    pergunta: 'Quem responde por esta pessoa?',
    campos: [
      { id: 'responsavel_nome', nome: 'Nome', maximo: 160, largo: true },
      { id: 'responsavel_parentesco', nome: 'É o quê da pessoa', maximo: 40 },
      { id: 'responsavel_cpf', nome: 'CPF', tipo: 'tel', maximo: 14, arruma: cpf },
      { id: 'responsavel_telefone', nome: 'Telefone', tipo: 'tel', maximo: 21, arruma: telefone },
    ],
  },
  pessoa: {
    nome: 'Registro',
    pergunta: 'Como está no documento?',
    campos: [
      { id: 'mae', nome: 'Nome da mãe', maximo: 160, largo: true },
      { id: 'sexo', nome: 'Sexo de registro', tipo: 'opcao', largo: true, opcoes: [{ v: 'feminino', t: 'Feminino' }, { v: 'masculino', t: 'Masculino' }, { v: 'intersexo', t: 'Intersexo' }] },
      { id: 'tratamento', nome: 'Como quer ser tratado', maximo: 60, largo: true, dica: 'Por exemplo: ela, ele, senhora.' },
    ],
  },
  conheceu: { nome: 'Como nos conheceu', pergunta: 'Como conheceu a clínica?', campos: [{ id: 'conheceu', nome: 'Como conheceu', maximo: 80, largo: true }] },
  recado: { get nome() { return pal.sozinho ? 'Recado' : 'Recado de balcão'; }, get pergunta() { return pal.sozinho ? 'O que lembrar quando a pessoa chegar?' : 'O que a recepção precisa saber?'; }, campos: [{ id: 'observacao', nome: 'Recado', tipo: 'longo', maximo: 500, largo: true, dica: 'Toda a equipe vê. Nada de saúde aqui: isso é prontuário.' }] },
};
export const PARENTESCO = ['Mãe', 'Pai', 'Filha', 'Filho', 'Esposa', 'Marido', 'Irmã', 'Irmão'];
export const CONHECEU = ['Indicação de conhecido', 'Indicação de profissional', 'Google', 'Instagram', 'Convênio', 'Passou na frente'];

export const CONSELHOS = ['CRM', 'CRO', 'COREN', 'CREFITO', 'CRP', 'CRN', 'CRF', 'CREFONO', 'CRBM', 'CREF', 'CRESS', 'CRTR', 'CRMV'];
/** "CRM 123456 SP", "crm/sp 123.456" e "CRO-SP 9876" viram conselho, número e estado. O que não der para ler fica vazio. */
export function leRegistro(t: string): { conselho: string; numero: string; uf: string } {
  const p = t.toUpperCase().split(/[^0-9A-Z.]+/).filter(Boolean);
  const conselho = p.find((x) => CONSELHOS.includes(x)) ?? '';
  const uf = p.find((x) => /^[A-Z]{2}$/.test(x)) ?? '';
  const numero = (p.find((x) => /^\d[\d.]*$/.test(x)) ?? '').replace(/\./g, '');
  return conselho && numero && uf ? { conselho, numero, uf } : { conselho: '', numero: '', uf: '' };
}
/** O estado em que mais gente da clínica tem registro. Com empate ou ninguém, fica vazio: não se adivinha. */
export function estadoDosColegas(v: (string | null)[]): string {
  const m = new Map<string, number>();
  for (const x of v) {
    const { uf } = leRegistro(x ?? '');
    if (uf) m.set(uf, (m.get(uf) ?? 0) + 1);
  }
  const [a, b] = [...m].sort((x, y) => y[1] - x[1]);
  return a && a[1] !== b?.[1] ? a[0] : '';
}
export const DE_QUEM_ASSINA: Record<'conselho' | 'cpf' | 'contato', { nome: string; campos: Def[] }> = {
  conselho: {
    nome: 'Registro no conselho',
    campos: [
      { id: 'conselho', nome: 'Conselho', tipo: 'opcao', largo: true, opcoes: CONSELHOS.map((v) => ({ v, t: v })) },
      { id: 'numero', nome: 'Número', maximo: 20, arruma: maiuscula },
      { id: 'uf', nome: 'Estado', maximo: 2, arruma: maiuscula },
    ],
  },
  cpf: { nome: 'CPF de quem assina', campos: [{ id: 'cpf', nome: 'CPF', tipo: 'tel', maximo: 14, arruma: cpf, largo: true, get dica() { return pal.receita ? 'Só aparece na receita de controle.' : undefined; } }] },
  contato: {
    nome: 'Contato no papel',
    campos: [
      { id: 'endereco', nome: 'Endereço', maximo: 200, largo: true, dica: 'Numa linha, como sai na folha.' },
      { id: 'telefone', nome: 'Telefone', tipo: 'tel', maximo: 21, arruma: telefone, largo: true },
    ],
  },
};
export type DaClinica = 'nome' | 'lugar' | 'fiscal' | 'contato' | 'tecnico';
export const DA_CLINICA: Record<DaClinica, { nome: string; campos: Def[] }> = {
  nome: { nome: 'Nome da clínica', campos: [{ id: 'nome', nome: 'Nome', maximo: 80, largo: true, dica: 'Como a equipe e quem é atendido conhecem.' }, { id: 'subtitulo', nome: 'Embaixo do nome', maximo: 60, largo: true, dica: 'Por exemplo: Clínica integrada.' }] },
  lugar: { nome: 'Endereço da clínica', campos: [...LUGAR, IBGE] },
  fiscal: {
    nome: 'Registro da empresa',
    campos: [
      { id: 'razao_social', nome: 'Razão social', maximo: 160, largo: true },
      { id: 'cnpj', nome: 'CNPJ', maximo: 18, arruma: cnpj, largo: true },
      { id: 'cpf', nome: 'CPF', tipo: 'tel', maximo: 14, arruma: cpf, largo: true, dica: 'Para quem atende sem empresa. Sai só no recibo, no recibo do ano e no de estorno.' },
      { id: 'inscricao_municipal', nome: 'Inscrição municipal', maximo: 30 },
      { id: 'cnes', nome: 'CNES', tipo: 'tel', maximo: 7, arruma: numeros(7) },
    ],
  },
  contato: { nome: 'Contato da clínica', campos: [{ id: 'telefone', nome: 'Telefone', tipo: 'tel', maximo: 21, arruma: telefone, largo: true }, { id: 'email', nome: 'E-mail', tipo: 'email', maximo: 160, largo: true }] },
  tecnico: { nome: 'Responsável técnico', campos: [{ id: 'responsavel_nome', nome: 'Nome', maximo: 160, largo: true }, { id: 'responsavel_registro', nome: 'Registro', maximo: 40, largo: true, get dica() { return pal.conselho ? `Por exemplo: ${pal.conselho} 000000 SP.` : 'Conselho, número e estado.'; } }] },
};

const t = (f: Valores, k: string): string => (typeof f[k] === 'string' ? (f[k] as string) : '');
/** O endereço numa linha, do jeito que o timbre escreve. Vazio quando não há rua nem cidade. */
export function numaLinha(f: Valores): string {
  if (!t(f, 'rua') && !t(f, 'cidade')) return '';
  const a = [t(f, 'rua'), t(f, 'numero'), t(f, 'complemento'), t(f, 'bairro')].filter(Boolean).join(', ');
  return [a, [t(f, 'cidade'), t(f, 'uf')].filter(Boolean).join(' '), t(f, 'cep') && `CEP ${cep(t(f, 'cep'))}`].filter(Boolean).join(', ');
}
const DO_LUGAR = [...LUGAR, IBGE];
/** O endereço de uma ficha como texto de campo, pronto para `Lugar.svelte`. */
export const lugarVazio = (f: Valores = {}): Record<string, string> => Object.fromEntries(DO_LUGAR.map((c) => [c.id, c.arruma ? c.arruma(t(f, c.id)) : t(f, c.id)]));
/** Só as partes do endereço que mudaram, como o servidor as recebe. */
export function deLugar(v: Record<string, string>, f: Valores = {}): Valores {
  const era = lugarVazio(f);
  return Object.fromEntries(DO_LUGAR.filter((c) => (v[c.id] ?? '').trim() !== era[c.id]).map((c) => [c.id, (v[c.id] ?? '').trim() || null]));
}
/** O que falta para receita e documento saírem completos. Criança sem CPF vai pelo do responsável: quem diz é o servidor. */
export const faltaNoPapel = (f: FichaBase): { cpf: boolean; lugar: boolean } => ({ cpf: (f.faltam.documento ?? []).includes('cpf'), lugar: !(t(f, 'rua') && t(f, 'cidade')) });
/** "Lia Coelho, filha". */
export const quemE = (f: Valores, k: 'emergencia' | 'responsavel'): string => [t(f, `${k}_nome`), t(f, `${k}_parentesco`).toLowerCase()].filter(Boolean).join(', ');
export const vazio = (f: Valores, b: Bloco): boolean => BLOCOS[b].campos.every((c) => !f[c.id]);

const NOMES: Record<string, string> = Object.fromEntries([...LUGAR, IBGE, ...BLOCOS.pessoa.campos, ...DA_CLINICA.fiscal.campos].map((c) => [c.id, c.id === 'cep' || c.id === 'cnpj' || c.id === 'cpf' || c.id === 'cnes' ? c.nome : c.nome.toLowerCase()]));
/** Na folha, quem trabalha sem empresa põe o CPF. Na nota, só o CNPJ serve. */
export const naFolha = (id: string, sozinho: boolean): string => (id === 'cnpj' && sozinho ? 'CNPJ ou CPF' : nomeDoCampo(id));
/** "rua, número e CEP", para dizer o que falta. */
export const nomeDoCampo = (id: string): string => NOMES[id] ?? { cpf: 'CPF', responsavel_nome: 'nome', responsavel_cpf: 'CPF', responsavel_parentesco: 'parentesco', conselho: 'conselho', endereco: 'endereço', telefone: 'telefone', responsavel_registro: 'registro do responsável técnico' }[id] ?? id;
