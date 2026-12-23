import { pal } from '../areas/palavras.svelte';
import type { Component } from 'svelte';
import { sessao } from './sessao.svelte';

/** As telas que existem. O menu só mostra o que está aqui e a pessoa pode ver. */
export interface Tela {
  raiz: string;
  nome: string;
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
  { raiz: 'hoje', nome: 'Hoje', diz: 'O que espera por você agora, com o porquê.', palavras: 'painel inicio', pode: () => sessao.pode('VerAgenda'), carrega: () => import('../telas/Hoje.svelte') },
  { raiz: 'agenda', nome: 'Agenda', secao: 'Clínica', pode: () => sessao.pode('VerAgenda'), carrega: () => import('../telas/Agenda.svelte') },
  { raiz: 'atendimento', nome: 'Atendimento', secao: 'Clínica', pode: () => sessao.pode('VerProntuario'), carrega: () => import('../telas/Atendimento.svelte') },
  { raiz: 'pacientes', get nome() { return pal.Uns; }, secao: 'Clínica', get diz() { return pal.bicho ? 'Ficha, tutor, história e documentos.' : 'Ficha, história, documentos e o que cada pessoa autorizou.'; }, palavras: 'ficha cadastro prontuario alergia pacientes animais tutor', pode: () => sessao.pode('VerFichaPaciente'), carrega: () => import('../telas/Pacientes.svelte') },
  { raiz: 'contatos', nome: 'Contatos', secao: 'Clínica', diz: 'Quem procurou a clínica, de onde veio e quem falta responder.', palavras: 'leads funil comercial campanha origem interessados novos', pode: () => (sessao.tem('novos_contatos') || sessao.tem('campanhas')) && sessao.pode('GerenciarCampanhas'), carrega: () => import('../telas/Contatos.svelte') },
  { raiz: 'interno', nome: 'Recados', secao: 'Clínica', diz: 'Conversas, tarefas, passagem do dia e mural.', palavras: 'equipe tarefas passagem mural avisos', pode: () => sessao.tem('recados'), carrega: () => import('../telas/Interno.svelte') },
  { raiz: 'receita', nome: 'Receitas', secao: 'Clínica', pode: () => sessao.pode('Prescrever'), carrega: () => import('../telas/Receita.svelte') },
  { raiz: 'documentos', nome: 'Documentos', secao: 'Clínica', get diz() { return `Atestado, exame, termo e o que o ${pal.dono} respondeu pelo celular.`; }, pode: () => sessao.pode('VerDocumentos'), carrega: () => import('../telas/Documentos.svelte') },
  { raiz: 'arcada', nome: 'Arcada', secao: 'Clínica', diz: 'A boca em 3D, os caminhos no próprio dente e o plano visita a visita.', pode: () => sessao.tem('arcada_3d') && sessao.pode('VerProntuario'), carrega: () => import('../telas/Arcada.svelte') },
  { raiz: 'infusao', nome: 'Infusão', secao: 'Clínica', diz: 'A sala com cada bolsa no nível de agora, a folha e a checagem.', pode: () => sessao.tem('infusao') && sessao.pode('VerProntuario'), carrega: () => import('../telas/Infusao.svelte') },
  { raiz: 'plano', nome: 'Planos alimentares', secao: 'Clínica', diz: 'O dia montado comida a comida, com a soma na hora, e as receitas da clínica.', palavras: 'dieta cardapio nutricao receita cozinha modelo alimento', pode: () => sessao.tem('nutricao') && sessao.pode('VerProntuario'), carrega: () => import('../telas/PlanoAlimentar.svelte') },
  { raiz: 'grupos', nome: 'Grupos', secao: 'Clínica', diz: 'A turma da academia: a medida, o plano e o que falta para cada pessoa.', palavras: 'academia crossfit box turma alunos equipe', pode: () => sessao.tem('grupos') && sessao.pode('VerFichaPaciente'), carrega: () => import('../telas/Grupos.svelte') },
  { raiz: 'empresas', nome: 'Empresas', secao: 'Clínica', diz: 'A visita técnica, o que ficou para acertar e até quando.', palavras: 'restaurante industria cozinha visita tecnica vigilancia responsavel pendencia', pode: () => sessao.tem('empresas') && sessao.pode('RegistrarRotina'), carrega: () => import('../telas/Empresas.svelte') },
  { raiz: 'internacao', nome: 'Internação', secao: 'Clínica', diz: 'Cada box com o próximo cuidado na hora, e o atrasado primeiro.', palavras: 'internado box gaiola canil gatil cuidado alta', pode: () => sessao.tem('internacao') && sessao.pode('VerProntuario'), carrega: () => import('../telas/Internacao.svelte') },
  { raiz: 'cirurgias', nome: 'Cirurgias', secao: 'Clínica', diz: 'Quem está na mesa, quem acorda e quem espera a vez.', palavras: 'centro cirurgico anestesia castracao operar', pode: () => sessao.tem('cirurgia_animal') && sessao.pode('VerProntuario'), carrega: () => import('../telas/Cirurgias.svelte') },
  { raiz: 'vacinas', nome: 'Vacinas', secao: 'Clínica', get diz() { return `Quem está para tomar dose, com a mensagem pronta para o ${pal.dono}.`; }, palavras: 'dose reforco carteira vencendo chamar', pode: () => sessao.tem('vacinas') && sessao.pode('VerFichaPaciente'), carrega: () => import('../telas/Vacinas.svelte') },
  { raiz: 'tutores', nome: 'Tutores', secao: 'Clínica', diz: 'Quem cuida de cada animal, com o contato e todos os bichos da pessoa.', palavras: 'dono responsavel cliente telefone', pode: () => sessao.tem('veterinaria') && sessao.pode('VerFichaPaciente'), carrega: () => import('../telas/Tutores.svelte') },
  { raiz: 'tratamentos', nome: 'Tratamentos', secao: 'Clínica', diz: 'Quem está em tratamento, em que sessão, e quem parou de vir.', palavras: 'sessoes pacote acompanhamento contadas', pode: () => sessao.tem('sessoes_fisio') && sessao.pode('VerFichaPaciente'), carrega: () => import('../telas/Tratamentos.svelte') },
  { raiz: 'orcamentos', nome: 'Orçamentos', secao: 'Dinheiro', diz: 'Quem chamar hoje, a chance de cada um, os convênios e a tabela de preços.', pode: () => sessao.pode('VenderPacote') || sessao.pode('VerFaturamento') || sessao.pode('LancarAtendimento'), carrega: () => import('../telas/Orcamentos.svelte') },
  { raiz: 'planos', nome: 'Planos', secao: 'Dinheiro', diz: 'O plano que a clínica vende: quem está dentro, o que ainda pode usar e o que entra todo mês.', palavras: 'clube assinatura mensalidade recorrente adesao carteirinha', pode: () => sessao.tem('planos') && sessao.pode('VenderPacote'), carrega: () => import('../telas/Planos.svelte') },
  { raiz: 'caixa', nome: 'Caixa', secao: 'Dinheiro', diz: 'O dinheiro do mês como um rio: o que entra, o que sai e o que falta confirmar.', pode: () => sessao.pode('VerFinanceiro'), carrega: () => import('../telas/Caixa.svelte') },
  { raiz: 'notas', get nome() { return sessao.tem('nota_fiscal') ? 'Notas e recibos' : 'Recibos'; }, secao: 'Dinheiro', diz: 'O papel de cada pagamento: a nota fiscal e o recibo, com os que não valem mais.', palavras: 'nota fiscal nfse recibo emitir xml contador comprovante segunda via imposto de renda', pode: () => sessao.pode('VerFinanceiro'), carrega: () => import('../telas/Notas.svelte') },
  { raiz: 'repasses', nome: 'Repasses', secao: 'Dinheiro', diz: 'Do atendimento até o que cada pessoa recebe, com a conta de cada valor.', pode: () => sessao.tem('repasses') && (sessao.pode('VerFinanceiro') || Boolean(sessao.eu?.usuario.profissional_id)), carrega: () => import('../telas/Repasses.svelte') },
  { raiz: 'direcao', nome: 'Direção', secao: 'Gestão', diz: 'A clínica num olhar: o que pede você, o dinheiro e a agenda contra o mês passado.', pode: () => sessao.pode('VerIndicadores'), carrega: () => import('../telas/Direcao.svelte') },
  { raiz: 'retorno', nome: 'Retorno', secao: 'Gestão', diz: 'Quem voltou porque alguém foi atrás, e quanto isso trouxe.', palavras: 'valeu pagou mensalidade espera falta campanha orcamento resultado', pode: () => sessao.pode('VerIndicadores'), carrega: () => import('../telas/Retorno.svelte') },
  { raiz: 'relatorios', nome: 'Relatórios', secao: 'Gestão', get diz() { return `O dia numa folha, os números que você perguntar e o que os ${pal.donos} acharam.`; }, palavras: 'rdo fechamento dia nps opiniao nota planilha excel faltas numeros', pode: () => sessao.pode('VerIndicadores') || sessao.pode('VerFinanceiro') || sessao.pode('VerFichaPaciente') || sessao.pode('VerAuditoria'), carrega: () => import('../telas/Relatorios.svelte') },
  { raiz: 'estoque', nome: 'Estoque', secao: 'Gestão', diz: 'Quando cada item acaba, e o que pedir hoje.', palavras: 'material lote validade compra pedido', pode: () => sessao.tem('estoque'), carrega: () => import('../telas/Estoque.svelte') },
  { raiz: 'vigilancia', nome: 'Vigilância', secao: 'Gestão', diz: 'Temperatura, validades, roteiros e esterilização, prontos para o fiscal.', palavras: 'vigilancia sanitaria anvisa fiscal geladeira vacina temperatura termometro autoclave esterilizacao pacote lote alvara licenca dedetizacao caixa dagua residuos roteiro ocorrencia', pode: () => sessao.tem('vigilancia') && sessao.pode('RegistrarRotina'), carrega: () => import('../vigilancia/Vigilancia.svelte') },
  { raiz: 'configuracoes', nome: 'Configurações', secao: 'Gestão', diz: 'Horário, feriados, equipe, regras e tudo que muda como a clínica funciona.', palavras: 'ajustes funcionamento horario feriado desconto papel validade', pode: () => configura() || sessao.pode('GerenciarUsuarios') || sessao.pode('GerenciarEquipe') || sessao.pode('VerAuditoria'), carrega: () => import('../telas/Configuracoes.svelte') },
  { raiz: 'salas', nome: 'Salas e atendimentos', dentro: 'configuracoes', diz: 'O que se marca, quanto dura e custa, onde se atende e por que se cancela.', palavras: 'sala consultorio aparelho equipamento tipo duracao preco valor preparo retorno cor internet motivo cancelar falta', pode: () => sessao.pode('GerenciarEquipe') && sessao.pode('VerAgenda'), carrega: () => import('../telas/Salas.svelte') },
  { raiz: 'regras', nome: 'Regras', dentro: 'configuracoes', diz: 'Quando acontece isto, o sistema faz aquilo.', palavras: 'automatico quando avisar travar desconto falta', pode: configura, carrega: () => import('../telas/Regras.svelte') },
  { raiz: 'modulos', nome: 'Módulos', dentro: 'configuracoes', diz: 'O que esta clínica usa, e quem usa.', palavras: 'ligar desligar recursos', pode: configura, carrega: () => import('../telas/Modulos.svelte') },
  { raiz: 'importar', nome: 'Importar e baixar', dentro: 'configuracoes', diz: 'Planilha que entra conferida, e tudo que é seu num arquivo.', palavras: 'trazer levar importar planilha excel csv exportar backup migrar sistema antigo baixar dados', pode: configura, carrega: () => import('../telas/Importar.svelte') },
  { raiz: 'clinica', nome: 'Dados da clínica', dentro: 'configuracoes', diz: 'Nome, CNPJ, endereço e responsável, como saem no papel.', palavras: 'cnpj cnes endereco telefone razao social nota fiscal inscricao responsavel tecnico', pode: configura, carrega: () => import('../telas/Dados.svelte') },
  { raiz: 'equipe', nome: 'Equipe', dentro: 'configuracoes', diz: 'Cargo de cada um, e o que foge do cargo.', palavras: 'quem pode o que pessoas permissoes cargo usuario convidar senha', pode: () => sessao.pode('GerenciarUsuarios'), carrega: () => import('../telas/Equipe.svelte') },
  { raiz: 'acessos', nome: 'Acessos', dentro: 'configuracoes', diz: 'Quem está dentro agora e o que foi recusado.', palavras: 'seguranca aparelhos entrou sessao encerrar', pode: () => sessao.pode('GerenciarUsuarios'), carrega: () => import('../telas/Acessos.svelte') },
  { raiz: 'historico', nome: 'Histórico', dentro: 'configuracoes', diz: 'Tudo que aconteceu, com nome e hora.', palavras: 'quem fez isso auditoria registro', pode: () => sessao.pode('VerAuditoria'), carrega: () => import('../telas/Historico.svelte') },
  { raiz: 'ia', nome: 'IA', dentro: 'configuracoes', diz: 'Ligar, limite por mês e cada pedido, com o que saiu daqui.', palavras: 'o que a ia fez inteligencia artificial acordo limite custo ouvir consulta', pode: () => configura() || sessao.pode('VerAuditoria') || sessao.tem('ia_escrita') || sessao.tem('ia_numeros'), carrega: () => import('../telas/Ia.svelte') },
  { raiz: 'ligacoes', nome: 'Ligações', dentro: 'configuracoes', diz: 'Outros sistemas ligados à clínica, com tudo que saiu e entrou.', palavras: 'integracao api webhook chave aviso calendario google agenda site botao whatsapp n8n make zapier conectar', pode: () => sessao.tem('api') && sessao.pode('GerenciarLigacoes'), carrega: () => import('../ligacoes/Ligacoes.svelte') },
  { raiz: 'meu-plano', nome: 'Meu plano', dentro: 'configuracoes', diz: 'O que o plano dá e quanto já foi usado.', palavras: 'limite uso espaco arquivos mensagens pessoas contrato assinatura', pode: configura, carrega: () => import('../ligacoes/MeuPlano.svelte') },
  { raiz: 'ajuda', nome: 'Ajuda da Silvea', dentro: '', diz: 'O que você pediu e o que a Silvea respondeu.', palavras: 'suporte socorro problema erro duvida falar chamado', pode: () => true, carrega: () => import('../ligacoes/Ajuda.svelte') },
  { raiz: 'comecar', nome: 'Primeiro dia', dentro: '', diz: 'Sete passos até o primeiro horário marcado.', palavras: 'comecar implantacao passos instalar novo guia', pode: () => configura() && sessao.pode('GerenciarUsuarios') && sessao.pode('EditarAgenda') && sessao.pode('EditarPaciente') && sessao.pode('ConfigurarFaturamento'), carrega: () => import('../telas/Comecar.svelte') },
  { raiz: 'conta', nome: 'Minha conta', dentro: '', palavras: 'pin senha assinatura certificado', pode: () => true, carrega: () => import('../telas/Conta.svelte') },
];

/** O que esta pessoa vê: o sistema da profissão dela, na ordem dela. O endereço direto continua valendo para o resto. */
export function doSistema(l: Tela[]): Tela[] {
  const sis = sessao.sistemas;
  if (!sis) return [];
  const areas = sessao.areas, jeito = sessao.jeito, { ehDoSistema, nomeDaTela, ordemDoMenu } = sis, ordem = ordemDoMenu(areas, jeito);
  const vez = (t: Tela): number => {
    const i = ordem.indexOf(t.raiz);
    return t.raiz === 'hoje' ? -1 : i < 0 ? ordem.length : i;
  };
  const dela = l.filter((t) => ehDoSistema(t.raiz, areas, jeito)).map((t) => {
    const nome = nomeDaTela(t.raiz, areas);
    // Odonto e estética vivem de orçamento: nelas ele sobe para o dia.
    const sobe = ordem.includes(t.raiz) && t.secao === 'Dinheiro';
    return nome || sobe ? Object.create(t, { ...(nome && { nome: { value: nome } }), ...(sobe && { secao: { value: 'Clínica' } }) }) as Tela : t;
  });
  const dia = dela.filter((t) => t.raiz === 'hoje' || t.secao === 'Clínica').sort((a, b) => vez(a) - vez(b));
  return [...dia, ...dela.filter((t) => !dia.includes(t))];
}
