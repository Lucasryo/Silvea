import { pal, QUEM_TRABALHA } from '../areas/palavras.svelte';
import { fazGuia, veConta } from '../convenios/guia';
import { achaAjuste } from '../config/ajustes';
import { origemDe } from '../pecas/lugar';
import { parado } from '../nucleo/parado.svelte';
import { pedidos } from '../nucleo/pedidos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { passos } from '../desfazer/passos.svelte';
import { semAcento } from '../nucleo/texto';

/**
 * O que se faz no sistema, nas palavras de quem procura. Ninguém digita "Equipe" quando quer convidar alguém: digita
 * "convidar" ou "secretária". Cada linha leva direto à janela certa, e só aparece para quem pode abrir a tela dela.
 */
export interface Lugar { t: string; /** A tela a que pertence. Sem ela, é de todo mundo. */ tela?: string; vai: string | (() => void); busca: string; se?: () => boolean }

const conta = (t: string, em: string, busca: string, se?: () => boolean): Lugar => ({ t, vai: `/conta?${em}`, busca, ...(se && { se }) });
const assina = (): boolean => sessao.pode('Prescrever') && Boolean(sessao.eu?.usuario.profissional_id);
const receitaDaCasa = (): string => (pal.receita ? 'receita ' : '');

export const LUGARES: Lugar[] = [
  { t: 'Convidar alguém para a equipe', tela: 'equipe', vai: '/equipe?nova=1', busca: `nova pessoa novo usuario adicionar cadastrar criar acesso funcionario colaborador profissional contratar login ${QUEM_TRABALHA}` },
  { t: 'Mudar o que alguém pode ver e fazer', tela: 'equipe', vai: '/equipe', busca: 'permissao acesso cargo liberar restringir autorizar funcionario equipe quem trabalha pessoas time' },
  { t: 'Tirar alguém da equipe', tela: 'equipe', vai: '/equipe', busca: 'demitir desligar saiu remover excluir acesso funcionario encerrar bloquear' },
  { t: 'Dar uma senha nova a alguém', tela: 'equipe', vai: '/equipe', busca: 'esqueceu perdeu celular segunda chave resetar redefinir funcionario equipe' },
  { t: 'Horário de quem atende', tela: 'configuracoes', se: () => sessao.pode('GerenciarUsuarios'), vai: '/configuracoes?em=atende', busca: 'medico doutor profissional escala turno jornada almoco pausa intervalo expediente dias agenda' },
  { t: 'Férias ou folga', tela: 'configuracoes', se: () => sessao.pode('GerenciarUsuarios') && sessao.pode('EditarAgenda'), vai: '/configuracoes?faz=folga', busca: 'licenca congresso viagem ausencia recesso bloquear fechar agenda' },
  { t: 'Fechar um dia da clínica', tela: 'configuracoes', se: () => sessao.pode('GerenciarEquipe'), vai: '/configuracoes?faz=fechar', busca: 'feriado recesso bloquear nao abre reforma' },
  { t: 'Bloquear um horário da agenda', tela: 'agenda', se: () => sessao.pode('EditarAgenda'), vai: () => { pedidos.fechar = { dia: sessao.hoje, quem: sessao.eu?.usuario.profissional_id ? `p:${sessao.eu.usuario.profissional_id}` : '', ini: 720, fim: 780, motivo: '' }; rota.vai('/agenda'); }, busca: 'fechar reuniao almoco compromisso particular indisponivel folga' },
  { t: 'Lista de espera', tela: 'agenda', vai: '/agenda?faz=espera', busca: 'fila encaixe vaga aguardando adiantar' },
  { t: 'Quem está na linha?', tela: 'agenda', se: () => sessao.pode('EditarAgenda'), vai: '/agenda?faz=linha', busca: 'telefone ligacao ligou ligando atender numero' },
  { t: 'Tela da sala de espera', tela: 'agenda', se: () => sessao.pode('MovimentarFila'), vai: '/agenda?faz=telas', busca: 'tv televisao monitor recepcao chamar chamada senha totem tablet' },
  { t: 'Serviço novo', tela: 'servicos', se: () => sessao.pode('GerenciarEquipe') || sessao.pode('ConfigurarFaturamento'), vai: '/servicos?faz=novo', busca: 'criar cadastrar procedimento consulta tipo atendimento preco valor duracao tempo' },
  { t: 'Mudar o preço de um serviço', tela: 'servicos', vai: '/servicos', busca: 'valor tabela consulta cobrar duracao tempo quanto dura' },
  { t: 'Reajustar os preços', tela: 'servicos', se: () => sessao.pode('ConfigurarFaturamento') && sessao.pode('GerenciarEquipe'), vai: '/servicos?faz=reajuste', busca: 'aumentar reajuste porcentagem todos tabela' },
  { t: 'Cadastrar um convênio', tela: 'servicos', se: () => sessao.pode('ConfigurarFaturamento'), vai: '/servicos/convenios', busca: 'plano de saude operadora unimed bradesco sulamerica amil hapvida cassi geap aceitar atender credenciar controle de convenio' },
  { t: 'Guias para digitar no portal', tela: 'convenios', se: () => Boolean(sessao.eu?.convenios) && fazGuia(), vai: '/convenios/guias', busca: 'guia tiss sadt convenio operadora unimed faturar faturamento enviar lote copiar imprimir' },
  { t: 'O que o convênio negou', tela: 'convenios', se: () => Boolean(sessao.eu?.convenios) && veConta(), vai: '/convenios/negados', busca: 'glosa recusa contestar recurso guia plano de saude' },
  { t: 'Documento novo', tela: 'documentos', vai: '/documentos/novo', busca: 'criar emitir atestado declaracao comparecimento pedido exame laudo relatorio encaminhamento termo consentimento contrato orientacao carta' },
  { t: 'Assinar o que falta', tela: 'receita', se: assina, vai: '/receita', busca: 'assinar receita documento pendente lote todas sem assinatura' },
  { t: 'Modelos de documento', tela: 'documentos', vai: '/documentos', busca: 'modelo atestado declaracao texto pronto arrumar editar' },
  { t: 'Como foi o mês', tela: 'direcao', vai: '/direcao', busca: 'mensal resultado faturamento numeros comparar mes passado lucro indicadores resumo' },
  { t: 'Meta do mês', tela: 'direcao', se: () => sessao.pode('DefinirMetas'), vai: '/direcao?faz=meta', busca: 'objetivo alvo definir quanto quero ganhar faturar' },
  { t: 'Quanto cada pessoa recebe', tela: 'repasses', se: () => sessao.pode('EditarFinanceiro'), vai: '/repasses/regras', busca: 'comissao porcentagem repasse divisao honorario salario regra medico profissional' },
  { t: 'Como foi o dia', tela: 'relatorios', se: () => sessao.pode('VerIndicadores') || sessao.pode('VerFinanceiro'), vai: '/relatorios/dia', busca: 'fechamento diario resumo rdo hoje ontem' },
  { t: 'O que acharam do atendimento', tela: 'relatorios', se: () => sessao.pode('VerIndicadores') || Boolean(sessao.eu?.usuario.profissional_id), vai: '/relatorios/opiniao', busca: 'opiniao pesquisa satisfacao avaliacao nota estrela nps comentario' },
  { t: 'Desfazer o que foi feito', vai: () => void (passos.historia = { de: origemDe(null) }), busca: 'apaguei apagou sem querer voltar recuperar lixeira restaurar erro engano' },
  { t: 'Quem mudou ou apagou', tela: 'historico', vai: '/historico', busca: 'auditoria registro log alterou excluiu' },
  { t: 'Dados que saem no papel', tela: 'clinica', vai: '/clinica', busca: 'timbre cabecalho rodape logo endereco telefone cnpj papel timbrado nome da clinica' },
  { t: 'Chave Pix da clínica', tela: 'clinica', vai: '/clinica?em=pix', busca: 'pix banco conta bancaria receber qr code' },
  { t: 'Trocar o cartão ou ver a fatura', tela: 'meu-plano', vai: '/meu-plano', busca: 'cartao fatura boleto assinatura silvea pagar plano mensalidade cancelar' },
  { t: 'Aumentar o plano', tela: 'meu-plano', vai: '/meu-plano', busca: 'mais pessoas vagas usuarios upgrade limite' },
  conta('Trocar a senha', 'faz=senha', 'mudar minha senha esqueci nova'),
  conta('Criar ou trocar o PIN', 'faz=pin', 'mudar esqueci codigo assinar numero'),
  conta('Confirmar o meu e-mail', 'em=email', 'mudar email'),
  conta('Segunda chave no celular', 'em=fator', 'duas etapas verificacao autenticador codigo seguranca celular perdido 2fa'),
  conta('Tela escura ou clara', 'em=cores', 'modo escuro noturno tema cor aparencia dark claro'),
  conta('O meu carimbo', 'em=carimbo', 'CRM CRO CRN CRP CRMV COREN conselho registro rqe especialidade assinatura nome no papel', assina),
  conta('Certificado digital', 'em=carimbo', 'icp a1 a3 nuvem assinar assinatura token', assina),
  conta('Frases prontas', 'em=frases', 'texto pronto atalho evolucao modelo anamnese barra', () => sessao.pode('EditarProntuario')),
  { t: 'Travar a tela', vai: () => parado.trava(), busca: 'bloquear cobrir esconder computador', se: () => Boolean(parado.limite) },
  { t: 'Sair da Silvea', vai: () => void sessao.sai(), busca: 'deslogar logout trocar de usuario encerrar' },
  { t: 'Tamanho do papel e impressora', tela: 'configuracoes', vai: '/configuracoes?em=papel', busca: `imprimir impressao a4 a5 folha ${receitaDaCasa()}documento recibo`, se: () => parado.valem?.has('papel') ?? true },
];

/** Palavras que ligam a frase e não dizem o que se quer. */
const LIGA = new Set('a o as os um uma de do da dos das em no na nos nas para pra por com e eu me meu minha meus minhas como onde que quero queria preciso fica faco faz esta ir ver abrir abre mostrar'.split(' '));
/** O gesto quase sempre está no botão que se vai achar: conta quando acha, e não atrapalha quando não. */
const GESTO = new Set('mudar trocar alterar editar ajustar configurar arrumar criar fazer novo nova adicionar incluir colocar por cadastrar botar pegar ligar ativar'.split(' '));

/** Tira o plural: "permissões" e "permissão" são a mesma busca. */
export function semPlural(p: string): string {
  if (p.length < 4) return p;
  return p.replace(/(?:oes|aes)$/, 'ao').replace(/([aeou])is$/, '$1l').replace(/ns$/, 'm').replace(/([rz])es$/, '$1').replace(/s$/, '');
}
/** "Médica" acha "médico": a pessoa digita de quem está falando. */
const raiz = (p: string): string => semPlural(p).replace(/^(.{4,})[ao]$/, '$1');
const palavras = (t: string): string[] => semAcento(t).split(/[^a-z0-9]+/).filter(Boolean);

/** Quanto o alvo responde: 0 não responde, e o nome vale mais que o assunto. */
export function pontua(nome: string, assunto: string, digitado: string[]): number {
  const n = palavras(nome).map(raiz), a = palavras(assunto).map(raiz);
  let p = 0;
  for (const d of digitado.map(raiz)) {
    const ini = (v: string[]): number => (v.includes(d) ? 1 : d.length > 2 && v.some((x) => x.startsWith(d)) ? 0.6 : 0);
    const x = Math.max(ini(n) * 2, ini(a));
    if (!x) return 0;
    p += x;
  }
  return p;
}

/** Os que melhor respondem, do mais certo ao menos, e no empate o de nome mais curto. Sem nada com a frase inteira, tenta sem o gesto: "mudar horário" vira "horário". */
export function acha<T>(v: T[], de: (x: T) => { nome: string; busca: string }, texto: string): T[] {
  const base = palavras(texto).filter((x) => !LIGA.has(x));
  if (!base.length) return [];
  const com = (q: string[]): T[] =>
    !q.length ? [] : v.map((x, i) => { const y = de(x); return { x, i, p: pontua(y.nome, y.busca, q), n: y.nome.length }; }).filter((r) => r.p).sort((a, b) => b.p - a.p || a.n - b.n || a.i - b.i).map((r) => r.x);
  const r = com(base);
  return r.length ? r : com(base.filter((x) => !GESTO.has(x)));
}

export interface Achado { t: string; faz: () => void; sub: string }
/** Um módulo como a busca precisa dele. */
export interface DoModulo { id: string; nome: string; texto: string; ligado: boolean }

export function achaLugar(texto: string, telas: ReadonlySet<string>, modulos: DoModulo[] = []): Achado[] {
  if (!texto.trim()) return [];
  const pode = LUGARES.filter((l) => (!l.tela || telas.has(l.tela)) && (!l.se || l.se()));
  const vai = (x: Lugar['vai']): (() => void) => (typeof x === 'string' ? () => rota.vai(x) : x);
  const onde = (l: Lugar): string => (!l.tela ? (typeof l.vai === 'string' ? 'Minha conta' : 'Ação') : l.tela === 'agenda' ? 'Agenda' : ['servicos', 'convenios', 'documentos', 'direcao', 'relatorios', 'repasses', 'receita'].includes(l.tela) ? 'Ir para lá' : 'Configurações');
  const a = acha(pode, (l) => ({ nome: l.t, busca: l.busca }), texto).slice(0, 5).map((l) => ({ t: l.t, faz: vai(l.vai), sub: onde(l) }));
  const j = telas.has('configuracoes') && (sessao.pode('ConfigurarModulos') || sessao.pode('GerenciarEquipe')) ? achaAjuste(texto, parado.valem).filter((x) => !a.some((y) => y.t === x.t)).slice(0, 4).map((x) => ({ t: x.t, faz: () => rota.vai(x.para), sub: 'Ajuste' })) : [];
  const m = acha(modulos, (x) => ({ nome: x.nome, busca: x.texto }), texto).slice(0, 3).map((x) => ({ t: x.nome, faz: () => rota.vai(`/modulos?ver=${x.id}`), sub: x.ligado ? 'Recurso ligado' : 'Recurso desligado' }));
  return [...a, ...j, ...m];
}
