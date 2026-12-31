import type { Area } from './papel';

/** O menu do painel: cinco assuntos, e só o aberto mostra as telas dele. Procurar acha tudo, também as ações. */
export interface Parte { v: string; t: string; p?: string }
export interface Assunto { g: string; t: string; l: Parte[] }
export const ASSUNTOS: Assunto[] = [
  { g: 'dinheiro', t: 'Financeiro', l: [
    { v: 'receita', t: 'Receita', p: 'mrr recorrente retencao turmas previsao atraso perda crescimento' }, { v: 'cobranca', t: 'Mensalidades', p: 'cobranca pagar recebi plano preco assinatura cartao atraso cupom desconto promocao' }, { v: 'gastos', t: 'Gastos', p: 'despesa custo sobra lucro' },
  ] },
  { g: 'gente', t: 'Administrativo', l: [
    { v: 'clinicas', t: 'Clínicas', p: 'cliente contrato' }, { v: 'abertura', t: 'Abertura', p: 'convite link teste funil porta whatsapp' }, { v: 'site', t: 'Site', p: 'planos ordem destaque cartao promocoes banner faixa janela entrada campanha anuncio dados empresa razao social cnpj endereco encarregado whatsapp contato rodape' }, { v: 'chamados', t: 'Chamados', p: 'suporte ajuda ticket' }, { v: 'implantacao', t: 'Implantação', p: 'chegada comecar trava' }, { v: 'saude', t: 'Saúde das clínicas', p: 'uso risco pontos' },
    { v: 'limites', t: 'Limites', p: 'teto plano uso' }, { v: 'recursos', t: 'Recursos', p: 'modulo ligar parar' }, { v: 'tarefas', t: 'Tarefas', p: 'fazer equipe' },
  ] },
  { g: 'casa', t: 'Operação', l: [
    { v: 'estrutura', t: 'Estrutura', p: 'servidor maquina banco reserva copia folga' }, { v: 'sistema', t: 'Sistema', p: 'caminhos disponibilidade' }, { v: 'erros', t: 'Erros' }, { v: 'registros', t: 'Registros', p: 'log' }, { v: 'alertas', t: 'Alertas', p: 'incidente plantao' },
  ] },
  { g: 'dev', t: 'Desenvolvimento', l: [
    { v: 'programa', t: 'Programa', p: 'dev versao migracao fila deploy' }, { v: 'api', t: 'API aberta', p: 'dev entregas webhook avisos' }, { v: 'ligacoes', t: 'Ligações', p: 'integracoes whatsapp parar provedor correio stripe cobranca' }, { v: 'chaves', t: 'Chaves de leitura', p: 'token grafana' },
  ] },
  { g: 'seguranca', t: 'Segurança', l: [{ v: 'auditoria', t: 'Auditoria', p: 'historico' }, { v: 'seguranca', t: 'Acessos', p: 'sessao' }, { v: 'equipe', t: 'Equipe', p: 'pessoas papel' }] },
];
export const INICIO: Parte = { v: 'visao', t: 'Visão geral', p: 'inicio' };
export const TELAS: Parte[] = [INICIO, ...ASSUNTOS.flatMap((a) => a.l)];
/** Endereço antigo continua abrindo o lugar certo. */
const ANTIGO: Record<string, string> = { planos: 'cobranca', assinaturas: 'cobranca', cupons: 'cobranca', banners: 'site', historico: 'auditoria', uso: 'saude', provedores: 'ligacoes', entregas: 'api' };
export const telaDe = (parte: string): Parte => TELAS.find((m) => m.v === (ANTIGO[parte] ?? parte)) ?? INICIO;
export const assuntoDe = (v: string): string => ASSUNTOS.find((a) => a.l.some((x) => x.v === v))?.g ?? '';
/** No celular ficam as quatro de quem está de plantão; o resto abre em Mais. */
export const PLANTAO = ['visao', 'clinicas', 'chamados', 'alertas'];

/** O que se faz direto do Procurar, para quem o papel deixa. */
export const ACOES: { t: string; p: string; h: string; de: Area[] }[] = [
  { t: 'Criar clínica', p: 'nova cliente', h: '#clinicas/nova', de: ['clientes'] },
  { t: 'Criar convite de abertura', p: 'link whatsapp teste novo', h: '#abertura/novo', de: ['clientes'] },
  { t: 'Avisar clínicas', p: 'recado comunicado', h: '#clinicas/avisa', de: ['clientes'] },
  { t: 'Ver as assinaturas', p: 'cartao cobranca atraso leitura', h: '#assinaturas', de: ['cobranca'] },
  { t: 'Criar cupom', p: 'desconto promocao codigo novo', h: '#cupons/novo', de: ['cobranca'] },
  { t: 'Lançar gasto', p: 'despesa novo', h: '#gastos/novo', de: ['cobranca'] },
  { t: 'Criar tarefa', p: 'nova fazer', h: '#tarefas/nova', de: ['clientes', 'cobranca', 'operacao'] },
  { t: 'Ver quem está perto do limite', p: 'teto venda', h: '#limites', de: ['clientes', 'cobranca', 'operacao'] },
  { t: 'Parar uma ligação em todas', p: 'integracao desligar', h: '#ligacoes', de: ['operacao'] },
];
