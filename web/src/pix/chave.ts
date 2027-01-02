import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';
import { diaCurto } from '../nucleo/tempo';
import { qualParcela, type Forma } from '../dinheiro/tipos';

export type TipoChave = 'cnpj' | 'cpf' | 'telefone' | 'email' | 'aleatoria';
export const TIPOS: { v: TipoChave; t: string }[] = [
  { v: 'cnpj', t: 'CNPJ' }, { v: 'telefone', t: 'Celular' }, { v: 'email', t: 'E-mail' }, { v: 'cpf', t: 'CPF' }, { v: 'aleatoria', t: 'Aleatória' },
];
export interface ChavePix { tipo: TipoChave; chave: string; nome: string; cidade: string; versao: number }
export interface CodigoPix { codigo: string; qr: { lado: number; traco: string }; valor: Centavos; nome: string; marca: string; /** O banco da clínica conta quando cair, e a conta fecha sozinha. */ sozinho: boolean; /** Por que este código não nasceu no banco, quando devia. */ porque?: string | null }
export interface Qual { id: string; nome: string; /** O endereço dele a Silvea já sabe. */ pronto: boolean; certificado: boolean; /** Conta também o Pix feito direto pela chave. */ lista: boolean; ensaia: boolean }
/** A ligação com o banco da clínica. Segredo nunca volta do servidor. */
export interface BancoLigado {
  estado: 'desligada' | 'certa' | 'com_problema';
  mostra: { banco?: string; nome?: string; onde?: string; identificacao?: string; email?: string; certificado?: string | null; lista?: boolean; ensaio?: boolean; cria?: boolean; /** O que o banco disse ao não deixar criar o código nele. */ sem_codigo?: string | null } | null;
  certificado_ate: Instante | null; ligada_em: Instante | null; olhou_em: Instante | null; erro: string | null;
  versao: number; /** Fechadas sozinhas em trinta dias. */ baixas: number; conferir: number; tem_chave: boolean;
  bancos: Qual[]; /** Só na máquina de quem desenvolve. */ pode_ensaiar: boolean; /** O da ficha da clínica. */ email: string | null;
}
export type PorqueConferir = 'valor' | 'ja_paga' | 'cancelada' | 'devolvido' | 'mes_fechado' | 'desfeita';
export interface PixEstranho { id: Id; lancamento_id: Id; valor: Centavos; era: Centavos; /** O dia da conta no caixa. */ dia: Dia; entrou_em: Instante; porque: PorqueConferir; descricao: string; paciente: { id: Id; nome: string } | null; versao: number }
/** O que houve com a conta que o código mostrava. */
export interface Caiu { valor: Centavos; entrou: boolean; falta: { id: Id; valor: Centavos; versao: number } | null; /** Entrou a mais nesta conta. */ credito: Centavos; /** O crédito que a pessoa pode usar nesta conta. */ saldo: Centavos }
export interface PixFalta { id: Id; valor: Centavos; veio: Centavos; /** O que veio era crédito da pessoa. */ do_credito: boolean; descricao: string; dia: Dia; paciente: { id: Id; nome: string }; versao: number }
export interface PixCredito { id: Id; valor: Centavos; descricao: string; dia: Dia; paciente: { id: Id; nome: string } }
export interface ContaDoPix { id: Id; descricao: string; valor: Centavos; paciente: { id: Id; nome: string } | null }
export interface ContaPossivel extends ContaDoPix { vence_em: Dia; versao: number; /** Só fecha com o valor exato. */ inteira?: boolean; pelo_nome?: boolean }
/** Um Pix que caiu na conta da clínica, lido do banco na hora. */
export interface PixUltimo { numero: string; valor: Centavos; quando: Instante; nome: string | null; recado: string | null; devolvido: boolean; conta: (ContaDoPix & { conferir: boolean; /** A conta que ele fechou voltou atrás, e o dinheiro ficou no banco. */ desfeita?: boolean }) | null; ja_no_caixa: ContaDoPix | null; sugere: ContaPossivel[] }
/** O que acontece se este Pix for desta conta. */
export function seFor(pix: Centavos, conta: Centavos, escreve: (v: Centavos) => string): string {
  if (pix < conta) return `faltam ${escreve(conta - pix)}`;
  return pix > conta ? `sobram ${escreve(pix - conta)} de crédito` : 'fecha a conta';
}
export interface DoBanco { itens: PixEstranho[]; faltas: PixFalta[]; creditos: PixCredito[]; parou: string | null; certificado_ate: Instante | null }
/** Onde achar, em cada banco da lista, o que a tela pede. */
export const ONDE_ACHA: Record<string, string> = {
  mercado_pago: 'No site do Mercado Pago, abra Suas integrações, crie uma aplicação e entre em Credenciais de produção. Copie o Access Token. A conta precisa ter uma chave Pix cadastrada lá.',
  efi: 'Na sua conta Efí, abra API e crie uma aplicação com a API Pix e as permissões cob.write, cob.read e pix.read. Depois crie o certificado em Meus Certificados e baixe o arquivo.',
};
/** A do Mercado Pago sem dinheiro de verdade. Só aparece na máquina de quem desenvolve. */
export const ONDE_ACHA_TESTE = 'Em Suas integrações, abra a aplicação e entre em Credenciais de teste. Copie o Access Token. Se a Silvea disser que não consegue ler com ele, crie em Contas de teste uma de vendedor e use a chave de produção dela.';
/** O que a pessoa pede ao gerente da conta, nos bancos que seguem o padrão do Banco Central. */
export const PEDIDO = 'Olá! Quero ligar o sistema da minha clínica à API Pix da nossa conta, no padrão do Banco Central. Preciso da permissão de criar e consultar cobranças (cob.write e cob.read) e de ler os Pix recebidos (pix.read), sem permissão de mandar nem devolver dinheiro. Vocês me enviam: o endereço da API Pix, o endereço de entrada (token), o Client ID, o Client Secret e o certificado, se for exigido?';
/** Quantos dias faltam para o certificado do banco vencer. Avisa um mês antes: o banco demora a dar outro. */
export function venceEm(ate: Instante | null, agora: number): number | null {
  if (!ate) return null;
  const d = Math.ceil((Date.parse(ate) - agora) / 864e5);
  return d <= 30 ? Math.max(0, d) : null;
}
/** Os arquivos que o banco dá: um .pfx, ou o certificado e a chave. */
export function servemOsArquivos(v: { name: string; size: number }[]): string {
  if (v.some((a) => !/\.(pfx|p12|crt|cer|pem|key|der)$/i.test(a.name))) return 'O certificado termina em .pfx, .p12, .crt, .cer, .pem ou .key.';
  if (v.length > 3) return 'São no máximo três arquivos: o certificado, a chave e o de quem emitiu.';
  return v.some((a) => a.size > 48_000) ? 'Grande demais para ser um certificado. Confira o arquivo.' : '';
}

export interface Aberta { id: Id; descricao: string; valor: Centavos; vence_em: string; atrasado: boolean; parcela: number | null; parcelas: number | null; /** É o que faltou daquela conta, paga a menos. */ resto_de?: Id | null; versao: number; daqui: boolean; /** O que já foi baixado do valor cheio. */ desconto?: Centavos; /** Mensalidade do plano não se paga com crédito. */ usa_credito?: boolean }
export interface Recebida { id: Id; descricao: string; valor: Centavos; forma: Forma | null; quando: Instante; /** Quanto já voltou para quem pagou. */ devolvido: Centavos; /** Entrou por este horário, e não por outro do mesmo dia. */ daqui: boolean }
export interface Balcao {
  paciente: { id: Id; nome: string };
  /** Vazio quando se recebe pela ficha, sem horário. */
  tipo: string;
  convenio: string | null;
  tem_pix: boolean;
  preco: Centavos | null;
  /** Um pacote de sessões cobre esta visita: o preço da tabela não se cobra de novo. */
  no_pacote?: boolean;
  /** Quem já paga esta visita: o plano da clínica ou o orçamento fechado. O preço da tabela não se cobra de novo. */
  coberta?: 'plano' | 'orcamento' | null;
  abertas: Aberta[];
  recebidas: Recebida[];
  /** O que a pessoa já pagou a mais e pode usar aqui. */
  credito?: Centavos;
  feitos: { id: Id; nome: string; valor: Centavos }[];
  /** O dinheiro voltou inteiro neste dia. Não se cobra sozinho: só quando alguém escolhe cobrar de novo. */
  devolvidos?: { id: Id; nome: string; valor: Centavos; dia: Dia }[];
}

/** O que dá para receber, na ordem em que a recepção resolveria: o de hoje, depois o que ficou para trás. */
export type Conta = { k: string; nome: string; diz: string; valor: Centavos; aberta?: Aberta; feitos?: Id[] };
export function contas(b: Balcao): Conta[] {
  const r: Conta[] = b.abertas.map((a) => ({ k: a.id, nome: a.descricao, diz: [qualParcela(a), a.atrasado || !a.daqui ? `${a.atrasado ? 'venceu' : 'vence'} em ${diaCurto(a.vence_em)}` : ''].filter(Boolean).join(', '), valor: a.valor, aberta: a }));
  const feito = b.feitos.reduce((s, f) => s + f.valor, 0);
  if (feito) r.unshift({ k: 'feitos', nome: b.feitos.map((f) => f.nome).join(', '), diz: b.tipo ? 'feito nesta visita' : 'atendimento já feito', valor: feito, feitos: b.feitos.map((f) => f.id) });
  // O preço do tipo só vale enquanto ninguém lançou nada deste horário.
  else if (b.preco && !b.convenio) r.unshift({ k: 'preco', nome: b.tipo, diz: 'preço da tabela', valor: b.preco });
  return r;
}

/** O devolvido que alguém escolheu cobrar de novo volta a ser um atendimento por pagar, só nesta janela. */
export const deNovo = (b: Balcao, quais: Id[]): Balcao => (quais.length ? { ...b, feitos: [...b.feitos, ...(b.devolvidos ?? []).filter((x) => quais.includes(x.id) && !b.feitos.some((f) => f.id === x.id))] } : b);
/** O que já vem marcado. No horário, tudo que o botão somou. Pela ficha, só o que venceu ou vence hoje, e sem isso a próxima parcela. */
export function escolhe(l: Conta[], hoje: Dia, sem_horario: boolean, dito?: { valor?: Centavos | null; conta?: Id | undefined }): string[] {
  const so = l.find((c) => c.k === dito?.conta) ?? (dito?.valor ? l.find((c) => c.valor === dito.valor) : undefined);
  if (so) return [so.k];
  if (dito?.valor) {
    // Um valor que não é o de nenhuma conta paga da primeira em diante, até onde der.
    const v: string[] = [];
    let soma = 0;
    for (const c of l) {
      if (soma >= dito.valor) break;
      v.push(c.k);
      soma += c.valor;
    }
    return v;
  }
  if (!sem_horario) return l.map((c) => c.k);
  const vence = l.filter((c) => !c.aberta || c.aberta.vence_em <= hoje);
  return (vence.length ? vence : l.slice(0, 1)).map((c) => c.k);
}
/** Um pagamento igual que já entrou hoje e não voltou: antes de receber de novo, a pessoa confirma que é outro. */
export const igualDeHoje = (b: Balcao, valor: Centavos | null): Recebida | undefined => (valor ? b.recebidas.find((r) => r.valor === valor && r.devolvido === 0) : undefined);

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
