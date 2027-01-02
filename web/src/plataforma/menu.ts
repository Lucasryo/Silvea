import type { Area, Papel } from './papel';

/** O menu do painel: primeiro o negócio, na ordem do dia do dono, e no fim o que é técnico. Só o assunto aberto mostra as telas dele. */
export interface Parte { v: string; t: string; p?: string; /** Só aparece para quem o papel deixa. */ so?: Area }
export interface Assunto { g: string; t: string; l: Parte[] }
export const ASSUNTOS: Assunto[] = [
  { g: 'gente', t: 'Clínicas', l: [
    { v: 'clinicas', t: 'Clínicas', p: 'cliente contrato' }, { v: 'chamados', t: 'Chamados', p: 'suporte ajuda ticket' }, { v: 'implantacao', t: 'Implantação', p: 'chegada comecar trava' }, { v: 'saude', t: 'Saúde das clínicas', p: 'uso risco pontos' },
    { v: 'limites', t: 'Limites', p: 'teto plano uso' }, { v: 'recursos', t: 'Recursos', p: 'modulo ligar parar' },
  ] },
  { g: 'venda', t: 'Vender', l: [
    { v: 'venda', t: 'Pronto para vender', p: 'conferencia compra parada checklist site stripe' }, { v: 'planos', t: 'Planos e cupons', p: 'preco pessoa a mais site ordem destaque cartao desconto promocao' }, { v: 'abertura', t: 'Abertura', p: 'convite link teste funil porta whatsapp' },
    { v: 'site', t: 'Site', p: 'promocoes banner faixa janela entrada campanha anuncio dados empresa razao social cnpj endereco encarregado whatsapp contato rodape' }, { v: 'provedores', t: 'Stripe e e-mail', p: 'certificado nuvem vidaas birdid safeid assinatura digital cobranca ligar chave correio provedor conta cartao', so: 'equipe' },
  ] },
  { g: 'dinheiro', t: 'Dinheiro', l: [
    { v: 'cobranca', t: 'Mensalidades', p: 'cobranca pagar recebi assinatura cartao atraso' }, { v: 'receita', t: 'Receita', p: 'mrr recorrente retencao turmas previsao atraso perda crescimento' }, { v: 'gastos', t: 'Gastos', p: 'despesa custo sobra lucro' },
  ] },
  { g: 'seguranca', t: 'Equipe', l: [
    { v: 'tarefas', t: 'Tarefas', p: 'fazer equipe' }, { v: 'equipe', t: 'Pessoas', p: 'equipe papel' }, { v: 'auditoria', t: 'O que mudou', p: 'auditoria historico' }, { v: 'seguranca', t: 'Acessos', p: 'sessao seguranca' }, { v: 'chaves', t: 'Chaves de leitura', p: 'token grafana' },
  ] },
  { g: 'casa', t: 'Técnico', l: [
    { v: 'erros', t: 'Erros', p: 'falha defeito' }, { v: 'alertas', t: 'Alertas', p: 'incidente plantao' }, { v: 'ligacoes', t: 'Ligações das clínicas', p: 'integracoes whatsapp parar' }, { v: 'estrutura', t: 'Estrutura', p: 'servidor maquina banco reserva copia folga' },
    { v: 'sistema', t: 'Sistema', p: 'caminhos disponibilidade' }, { v: 'registros', t: 'Registros', p: 'log' }, { v: 'api', t: 'API aberta', p: 'dev entregas webhook avisos' }, { v: 'programa', t: 'Programa', p: 'dev versao migracao fila deploy' },
  ] },
];
export const INICIO: Parte = { v: 'visao', t: 'Visão geral', p: 'inicio' };
export const TELAS: Parte[] = [INICIO, ...ASSUNTOS.flatMap((a) => a.l)];
/** Endereço antigo continua abrindo o lugar certo. */
const ANTIGO: Record<string, string> = { assinaturas: 'cobranca', notas: 'cobranca', cupons: 'planos', banners: 'site', historico: 'auditoria', uso: 'saude', entregas: 'api' };
export const telaDe = (parte: string): Parte => TELAS.find((m) => m.v === (ANTIGO[parte] ?? parte)) ?? INICIO;
export const assuntoDe = (v: string): string => ASSUNTOS.find((a) => a.l.some((x) => x.v === v))?.g ?? '';
/** No celular ficam as quatro de quem está de plantão; o resto abre em Mais. */
const PLANTAO = ['visao', 'clinicas', 'chamados', 'alertas'];
/** Quem cuida do dinheiro leva as mensalidades no bolso: o alerta grave já aparece na Visão geral. */
export const plantaoDe = (papel: Papel): string[] => (papel === 'dono' || papel === 'financeiro' ? PLANTAO.map((v) => (v === 'alertas' ? 'cobranca' : v)) : PLANTAO);

/** O que se faz direto do Procurar, para quem o papel deixa. */
export const ACOES: { t: string; p: string; h: string; de: Area[] }[] = [
  { t: 'Criar clínica', p: 'nova cliente', h: '#clinicas/nova', de: ['clientes'] },
  { t: 'Conferir se está pronto para vender', p: 'compra parada stripe porta', h: '#venda', de: ['equipe', 'clientes', 'cobranca'] },
  { t: 'Criar convite de abertura', p: 'link whatsapp teste novo', h: '#abertura/novo', de: ['clientes'] },
  { t: 'Avisar clínicas', p: 'recado comunicado', h: '#clinicas/avisa', de: ['clientes'] },
  { t: 'Emitir as notas do mês', p: 'nota fiscal mensalidade numero', h: '#notas', de: ['cobranca'] },
  { t: 'Ver as assinaturas', p: 'cartao cobranca atraso leitura', h: '#assinaturas', de: ['cobranca'] },
  { t: 'Criar cupom', p: 'desconto promocao codigo novo', h: '#cupons/novo', de: ['cobranca'] },
  { t: 'Lançar gasto', p: 'despesa novo', h: '#gastos/novo', de: ['cobranca'] },
  { t: 'Criar tarefa', p: 'nova fazer', h: '#tarefas/nova', de: ['clientes', 'cobranca', 'operacao'] },
  { t: 'Ver quem está perto do limite', p: 'teto venda', h: '#limites', de: ['clientes', 'cobranca', 'operacao'] },
  { t: 'Parar uma ligação em todas', p: 'integracao desligar', h: '#ligacoes', de: ['operacao'] },
];
