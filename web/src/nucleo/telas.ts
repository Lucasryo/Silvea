import type { Component } from 'svelte';
import type { NomeIcone } from '../pecas/icones';
import { sessao } from './sessao.svelte';

/** As telas que existem. O menu só mostra o que está aqui e a pessoa pode ver. */
export interface Tela {
  raiz: string;
  nome: string;
  icone: NomeIcone;
  /** A seção do menu. Sem ela, fica no alto, sem nome. */
  secao?: 'Clínica' | 'Dinheiro' | 'Gestão';
  pode: () => boolean;
  /** Uma linha para o cartão do menu. */
  diz?: string;
  /** Mora dentro de outra: não aparece no menu, e a mãe fica marcada. Vazio é tela que só a busca e o perfil abrem. */
  dentro?: string;
  /** Outras palavras com que a pessoa procuraria. */
  palavras?: string;
  carrega: () => Promise<{ default: Component }>;
}
const configura = (): boolean => sessao.pode('ConfigurarModulos');
export const TELAS: Tela[] = [
  { raiz: 'hoje', nome: 'Hoje', icone: 'casa', diz: 'O que espera por você agora, com o porquê.', palavras: 'painel inicio', pode: () => sessao.pode('VerAgenda'), carrega: () => import('../telas/Hoje.svelte') },
  { raiz: 'agenda', nome: 'Agenda', icone: 'agenda', secao: 'Clínica', pode: () => sessao.pode('VerAgenda'), carrega: () => import('../telas/Agenda.svelte') },
  { raiz: 'atendimento', nome: 'Atendimento', icone: 'pessoa', secao: 'Clínica', pode: () => sessao.pode('VerProntuario'), carrega: () => import('../telas/Atendimento.svelte') },
  { raiz: 'pacientes', nome: 'Pacientes', icone: 'gente', secao: 'Clínica', diz: 'Ficha, história, documentos e o que cada pessoa autorizou.', palavras: 'ficha cadastro prontuario alergia', pode: () => sessao.pode('VerFichaPaciente'), carrega: () => import('../telas/Pacientes.svelte') },
  { raiz: 'contatos', nome: 'Contatos', icone: 'telefone', secao: 'Clínica', diz: 'Quem procurou a clínica, de onde veio e quem falta responder.', palavras: 'leads funil comercial campanha origem interessados novos', pode: () => (sessao.tem('novos_contatos') || sessao.tem('campanhas')) && sessao.pode('GerenciarCampanhas'), carrega: () => import('../telas/Contatos.svelte') },
  { raiz: 'interno', nome: 'Recados', icone: 'conversa', secao: 'Clínica', diz: 'Conversas, tarefas, passagem do dia e mural.', palavras: 'equipe tarefas passagem mural avisos', pode: () => sessao.tem('recados'), carrega: () => import('../telas/Interno.svelte') },
  { raiz: 'receita', nome: 'Receitas', icone: 'receita', secao: 'Clínica', pode: () => sessao.pode('Prescrever'), carrega: () => import('../telas/Receita.svelte') },
  { raiz: 'documentos', nome: 'Documentos', icone: 'documento', secao: 'Clínica', diz: 'Atestado, exame, termo e o que o paciente respondeu pelo celular.', pode: () => sessao.pode('VerDocumentos'), carrega: () => import('../telas/Documentos.svelte') },
  { raiz: 'arcada', nome: 'Arcada', icone: 'dente', secao: 'Clínica', diz: 'A boca em 3D, os caminhos no próprio dente e o plano visita a visita.', pode: () => sessao.tem('arcada_3d') && sessao.pode('VerProntuario'), carrega: () => import('../telas/Arcada.svelte') },
  { raiz: 'infusao', nome: 'Infusão', icone: 'gotas', secao: 'Clínica', diz: 'A sala com cada bolsa no nível de agora, a folha e a checagem.', pode: () => sessao.tem('infusao') && sessao.pode('VerProntuario'), carrega: () => import('../telas/Infusao.svelte') },
  { raiz: 'orcamentos', nome: 'Orçamentos', icone: 'carteira', secao: 'Dinheiro', diz: 'Quem chamar hoje, a chance de cada um, os convênios e a tabela de preços.', pode: () => sessao.pode('VenderPacote') || sessao.pode('VerFaturamento') || sessao.pode('LancarAtendimento'), carrega: () => import('../telas/Orcamentos.svelte') },
  { raiz: 'planos', nome: 'Planos', icone: 'coracao', secao: 'Dinheiro', diz: 'O plano que a clínica vende: quem está dentro, o que ainda pode usar e o que entra todo mês.', palavras: 'clube assinatura mensalidade recorrente adesao carteirinha', pode: () => sessao.tem('planos') && sessao.pode('VenderPacote'), carrega: () => import('../telas/Planos.svelte') },
  { raiz: 'caixa', nome: 'Caixa', icone: 'caixa', secao: 'Dinheiro', diz: 'O dinheiro do mês como um rio: o que entra, o que sai e o que falta confirmar.', pode: () => sessao.pode('VerFinanceiro'), carrega: () => import('../telas/Caixa.svelte') },
  { raiz: 'notas', get nome() { return sessao.tem('nota_fiscal') ? 'Notas e recibos' : 'Recibos'; }, icone: 'nota', secao: 'Dinheiro', diz: 'O papel de cada pagamento: a nota fiscal e o recibo, com os que não valem mais.', palavras: 'nota fiscal nfse recibo emitir xml contador comprovante segunda via imposto de renda', pode: () => sessao.pode('VerFinanceiro'), carrega: () => import('../telas/Notas.svelte') },
  { raiz: 'repasses', nome: 'Repasses', icone: 'parte', secao: 'Dinheiro', diz: 'Do atendimento até o que cada pessoa recebe, com a conta de cada valor.', pode: () => sessao.tem('repasses') && (sessao.pode('VerFinanceiro') || Boolean(sessao.eu?.usuario.profissional_id)), carrega: () => import('../telas/Repasses.svelte') },
  { raiz: 'direcao', nome: 'Direção', icone: 'barras', secao: 'Gestão', diz: 'A clínica num olhar: o que pede você, o dinheiro e a agenda contra o mês passado.', pode: () => sessao.pode('VerIndicadores'), carrega: () => import('../telas/Direcao.svelte') },
  { raiz: 'retorno', nome: 'Retorno', icone: 'volta', secao: 'Gestão', diz: 'Quem voltou porque alguém foi atrás, e quanto isso trouxe.', palavras: 'valeu pagou mensalidade espera falta campanha orcamento resultado', pode: () => sessao.pode('VerIndicadores'), carrega: () => import('../telas/Retorno.svelte') },
  { raiz: 'relatorios', nome: 'Relatórios', icone: 'papel', secao: 'Gestão', diz: 'O dia numa folha, os números que você perguntar e o que os pacientes acharam.', palavras: 'rdo fechamento dia nps opiniao nota planilha excel faltas numeros', pode: () => sessao.pode('VerIndicadores') || sessao.pode('VerFinanceiro') || sessao.pode('VerFichaPaciente') || sessao.pode('VerAuditoria'), carrega: () => import('../telas/Relatorios.svelte') },
  { raiz: 'estoque', nome: 'Estoque', icone: 'cubo', secao: 'Gestão', diz: 'Quando cada item acaba, e o que pedir hoje.', palavras: 'material lote validade compra pedido', pode: () => sessao.tem('estoque'), carrega: () => import('../telas/Estoque.svelte') },
  { raiz: 'configuracoes', nome: 'Configurações', icone: 'marca', secao: 'Gestão', diz: 'Horário, feriados, equipe, regras e tudo que muda como a clínica funciona.', palavras: 'ajustes funcionamento horario feriado desconto papel validade', pode: () => configura() || sessao.pode('GerenciarUsuarios') || sessao.pode('GerenciarEquipe') || sessao.pode('VerAuditoria'), carrega: () => import('../telas/Configuracoes.svelte') },
  { raiz: 'salas', nome: 'Salas e atendimentos', icone: 'agenda', dentro: 'configuracoes', diz: 'O que se marca, quanto dura e custa, onde se atende e por que se cancela.', palavras: 'sala consultorio aparelho equipamento tipo duracao preco valor preparo retorno cor internet motivo cancelar falta', pode: () => sessao.pode('GerenciarEquipe') && sessao.pode('VerAgenda'), carrega: () => import('../telas/Salas.svelte') },
  { raiz: 'regras', nome: 'Regras', icone: 'lista', dentro: 'configuracoes', diz: 'Quando acontece isto, o sistema faz aquilo.', palavras: 'automatico quando avisar travar desconto falta', pode: configura, carrega: () => import('../telas/Regras.svelte') },
  { raiz: 'modulos', nome: 'Módulos', icone: 'cubo', dentro: 'configuracoes', diz: 'O que esta clínica usa, e quem usa.', palavras: 'ligar desligar recursos', pode: configura, carrega: () => import('../telas/Modulos.svelte') },
  { raiz: 'importar', nome: 'Importar e baixar', icone: 'troca', dentro: 'configuracoes', diz: 'Planilha que entra conferida, e tudo que é seu num arquivo.', palavras: 'trazer levar importar planilha excel csv exportar backup migrar sistema antigo baixar dados', pode: configura, carrega: () => import('../telas/Importar.svelte') },
  { raiz: 'clinica', nome: 'Dados da clínica', icone: 'predio', dentro: 'configuracoes', diz: 'Nome, CNPJ, endereço e responsável, como saem no papel.', palavras: 'cnpj cnes endereco telefone razao social nota fiscal inscricao responsavel tecnico', pode: configura, carrega: () => import('../telas/Dados.svelte') },
  { raiz: 'equipe', nome: 'Equipe', icone: 'gente', dentro: 'configuracoes', diz: 'Cargo de cada um, e o que foge do cargo.', palavras: 'quem pode o que pessoas permissoes cargo usuario convidar senha', pode: () => sessao.pode('GerenciarUsuarios'), carrega: () => import('../telas/Equipe.svelte') },
  { raiz: 'acessos', nome: 'Acessos', icone: 'escudo', dentro: 'configuracoes', diz: 'Quem está dentro agora e o que foi recusado.', palavras: 'seguranca aparelhos entrou sessao encerrar', pode: () => sessao.pode('GerenciarUsuarios'), carrega: () => import('../telas/Acessos.svelte') },
  { raiz: 'historico', nome: 'Histórico', icone: 'historia', dentro: 'configuracoes', diz: 'Tudo que aconteceu, com nome e hora.', palavras: 'quem fez isso auditoria registro', pode: () => sessao.pode('VerAuditoria'), carrega: () => import('../telas/Historico.svelte') },
  { raiz: 'ia', nome: 'IA', icone: 'gotas', dentro: 'configuracoes', diz: 'Ligar, limite por mês e cada pedido, com o que saiu daqui.', palavras: 'o que a ia fez inteligencia artificial acordo limite custo ouvir consulta', pode: () => configura() || sessao.pode('VerAuditoria') || sessao.tem('ia_escrita') || sessao.tem('ia_numeros'), carrega: () => import('../telas/Ia.svelte') },
  { raiz: 'comecar', nome: 'Primeiro dia', icone: 'sol', dentro: '', diz: 'Seis passos até o primeiro horário marcado.', palavras: 'comecar implantacao passos instalar novo guia', pode: () => configura() && sessao.pode('GerenciarUsuarios') && sessao.pode('EditarAgenda') && sessao.pode('EditarPaciente') && sessao.pode('ConfigurarFaturamento'), carrega: () => import('../telas/Comecar.svelte') },
  { raiz: 'conta', nome: 'Minha conta', icone: 'pessoa', dentro: '', palavras: 'pin senha assinatura certificado', pode: () => true, carrega: () => import('../telas/Conta.svelte') },
];
