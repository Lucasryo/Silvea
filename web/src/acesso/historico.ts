import { pal } from '../areas/palavras.svelte';
import type { Registro } from '../gestao/tipos';
import { hora, SEMANA } from '../nucleo/tempo';

/** Cada registro vira uma frase com sujeito, verbo e de quem se trata. */
const FEZ: Record<string, string> = {
  entrou: 'entrou no sistema', saiu: 'saiu do sistema', trocou_senha: 'trocou a senha', trocou_pin: 'trocou o PIN', criou_pessoa: 'criou o acesso de alguém', encerrou_acesso: 'encerrou acessos',
  leu_prontuario: 'abriu o prontuário', abriu_atendimento: 'começou o atendimento', encerrou_atendimento: 'encerrou o atendimento', emendou_atendimento: 'acrescentou ao atendimento já encerrado',
  registrou_alergia: 'registrou uma alergia', retirou_alergia: 'retirou uma alergia', perguntou_alergia: 'perguntou de alergia', criou_receita: 'começou uma receita', apagou_receita: 'apagou o rascunho da receita', assinou_receita: 'assinou uma receita', cancelou_receita: 'cancelou uma receita',
  criou_infusao: 'começou uma folha de infusão', assinou_infusao: 'assinou a folha de infusão', checou_infusao: 'checou a infusão', corrigiu_checagem: 'corrigiu uma checagem', encerrou_infusao: 'encerrou a infusão', suspendeu_infusao: 'suspendeu a infusão',
  fez_avaliacao: 'fez uma avaliação', mudou_avaliacao: 'mudou uma avaliação', apagou_avaliacao: 'apagou uma avaliação', registrou_vacina: 'registrou uma vacina', mudou_vacina: 'mudou uma vacina', apagou_vacina: 'apagou uma vacina',
  criou_tutor: 'cadastrou um tutor', mudou_tutor: 'mudou o cadastro do tutor', criou_animal: 'cadastrou um animal', mudou_animal: 'mudou a ficha do animal', trocou_tutor: 'trocou o tutor do animal',
  internou: 'começou uma internação', mudou_internacao: 'mudou a internação', fez_cuidado: 'fez um cuidado da internação', deu_alta: 'deu alta da internação',
  criou_alimento: 'criou um alimento', mudou_alimento: 'mudou um alimento', tirou_alimento: 'tirou um alimento da lista', criou_receita_de_cozinha: 'criou uma receita de cozinha', mudou_receita_de_cozinha: 'mudou uma receita de cozinha', tirou_receita_de_cozinha: 'tirou uma receita de cozinha da lista',
  criou_plano_alimentar: 'começou um plano alimentar', copiou_plano_alimentar: 'copiou um plano alimentar', guardou_modelo_alimentar: 'guardou um modelo de plano alimentar', apagou_plano_alimentar: 'apagou o rascunho do plano alimentar', valeu_plano_alimentar: 'pôs um plano alimentar para valer', encerrou_plano_alimentar: 'encerrou um plano alimentar',
  abriu_tratamento: 'abriu um tratamento', mudou_tratamento: 'mudou um tratamento', contou_sessao: 'contou uma sessão', tirou_sessao: 'tirou uma sessão da conta', marcou_aplicacao: 'registrou uma aplicação', mudou_aplicacao: 'mudou uma aplicação',
  guardou_sigilosa: 'guardou uma anotação sigilosa', mudou_sigilosa: 'mudou uma anotação sigilosa', apagou_sigilosa: 'apagou uma anotação sigilosa', mudou_areas: 'mudou as áreas da clínica', mudou_area: 'mudou a área de um profissional',
  mudou_arcada: 'mudou a arcada', orcou_arcada: 'fez orçamento pela arcada', criou_documento: 'começou um documento', emitiu_documento: 'emitiu um documento', cancelou_documento: 'cancelou um documento', apagou_rascunho: 'apagou um rascunho', leu_documento: 'abriu um documento clínico', mudou_modelo: 'mudou um modelo de documento',
  criou_link: 'criou um link para o celular do paciente', paciente_abriu_link: 'abriu o link', link_encerrado_por_erros: 'fechou depois de cinco datas erradas', paciente_assinou: 'assinou pelo celular', paciente_enviou_preconsulta: 'enviou a preparação da consulta', paciente_respondeu: 'respondeu ao orçamento',
  ouviu: 'ligou a escuta da consulta, com o sim do paciente', apagou_conversa: 'apagou uma conversa ouvida', ligou_ia: 'ligou a IA', desligou_ia: 'desligou a IA', consentimento: 'anotou o que o paciente autorizou',
  registrou_consentimento: 'anotou o que o paciente autorizou', conferiu_aviso: 'conferiu um aviso do paciente', conferiu_preconsulta: 'conferiu a preparação da consulta', mudou_a_situacao: 'mudou a situação do horário', chegou: 'registrou a chegada',
  bloqueou: 'bloqueou um horário', tirou_o_bloqueio: 'liberou um horário', entrou_na_espera: 'pôs alguém na espera', saiu_da_espera: 'tirou alguém da espera', criou_feriado: 'fechou um dia', tirou_feriado: 'reabriu um dia', mudou_o_horario: 'mudou o horário da clínica', mudou_a_ordem: 'mudou a ordem das regras',
  mudou_marca: 'mudou o que sai no papel', mudou_modulo: 'mudou um módulo', pediu_modulo: 'pediu um módulo à Silvea', passou_o_dia: 'passou o dia', recebeu_o_dia: 'recebeu o dia', publicou: 'pôs um aviso no mural', baixou: 'baixou uma planilha', tratou: 'respondeu a uma opinião', mudou_acesso: 'mudou o acesso de alguém', mudou_pessoa: 'mudou os dados de alguém da equipe',
  juntou_fichas: 'juntou duas fichas', separou_fichas: 'separou duas fichas', disse_pessoas_diferentes: 'disse que são pessoas diferentes', voltou_a_comparar: 'voltou a comparar duas fichas', levou_ficha: 'baixou a ficha inteira', levou_dados: 'baixou todos os dados da clínica', baixou_pasta: 'baixou a pasta do contador',
  registrou_exame: 'registrou um exame', importou: 'trouxe uma planilha', desfez_importacao: 'desfez uma planilha', ligou_fator: 'ligou a segunda chave', desligou_fator: 'desligou a segunda chave', trocou_reservas: 'fez novos códigos de reserva', exigiu_fator: 'mudou quem precisa da segunda chave', zerou_fator: 'tirou a segunda chave de alguém', esqueceu_aparelho: 'pediu o código de novo num aparelho',
  enviou_arquivo: 'guardou um arquivo na ficha', excluiu_arquivo: 'tirou um arquivo da ficha', trouxe_arquivo: 'trouxe de volta um arquivo', mudou_arquivo: 'mudou os dados de um arquivo', retirou_exame: 'retirou um exame', trouxe_exame: 'trouxe de volta um exame', ligou_paciente: 'ligou o contato à ficha',
  deu_senha: 'deu uma senha nova a alguém', ligou_certificado: 'ligou o certificado digital', tirou_certificado: 'tirou o certificado digital',
  vendeu_plano: 'pôs alguém num plano da clínica', renovou_plano: 'renovou um plano', cancelou_plano: 'cancelou um plano', reabriu_plano: 'reabriu um plano', usou_plano: 'usou uma consulta do plano', desfez_uso: 'devolveu um uso do plano', gravou_plano: 'mudou um plano da clínica',
  ligou_tela: 'ligou a tela de chamada', desligou_tela: 'desligou a tela de chamada', mudou_tela: 'mudou a tela de chamada', chamou: 'chamou na tela', tirou_da_tela: 'tirou o nome da tela',
  mudou_etapa: 'mudou a etapa de um contato', virou_paciente: 'transformou o contato em paciente', soltou_paciente: 'separou o contato do paciente', gravou_origem: 'disse de onde veio o contato', gravou_gasto: 'anotou quanto gastou em divulgação', preparou: 'preparou uma campanha',

  marcou_engano: 'disse que o registro era de outra pessoa', mudou_de_paciente: 'levou o atendimento para outra pessoa', deu_desconto: 'deu um desconto', trocou_a_forma: 'trocou a forma de pagamento', trocou_pix: 'trocou a chave Pix', conciliou: 'conferiu o extrato', dividiu: 'dividiu um pagamento em formas', recebeu: 'recebeu um pagamento', pediu: 'pediu uma autorização',
  avisou_atraso: 'avisou de um atraso', comecou: 'começou um atendimento', faltou: 'marcou uma falta', finalizou: 'finalizou um atendimento', dispensou_retorno: 'dispensou o retorno', pediu_retorno: 'pediu um retorno', marcou_pelo_link: 'marcou pelo celular', mudou_a_nota: 'mudou a nota do horário', mudou_de_lugar: 'mudou o horário de lugar', mudou_o_convenio: 'trocou o convênio do horário', mudou_o_tipo: 'trocou o tipo de atendimento', voltou: 'voltou um passo no horário',
  contagem: 'contou o estoque', entrada: 'deu entrada no estoque', perda: 'registrou uma perda no estoque', uso: 'deu saída no estoque', gravou: 'guardou uma frase', aprovou: 'aprovou uma mensagem', mandou_por_fora: 'marcou a mensagem como enviada', mudou_a_poltrona: 'trocou a poltrona', definiu: 'definiu uma meta', montou: 'montou um orçamento', respondeu: 'anotou a resposta do orçamento',
  criou_regra: 'criou uma regra de repasse', encerrou_regra: 'encerrou uma regra de repasse', ajustou: 'ajustou um repasse', fechou: 'fechou o mês de repasse', fez: 'fez uma tarefa', mudou_nome: 'mudou o nome de alguém',
  marcou_pela_ligacao: 'marcou um horário por outro sistema', confirmou_pela_ligacao: 'confirmou um horário por outro sistema', cancelou_pela_ligacao: 'desmarcou um horário por outro sistema', criou_pela_ligacao: 'pôs um cadastro por outro sistema', mudou_pela_ligacao: 'mudou um cadastro por outro sistema', leu_pela_ligacao: 'leu um cadastro por outro sistema',
  criou_pelo_site: 'chegou pelo botão do site', confirmou_pela_resposta: 'confirmou um horário pela resposta da pessoa', cancelou_pela_resposta: 'desmarcou um horário pela resposta da pessoa', saiu_pela_ligacao: 'mandou uma mensagem pelo WhatsApp oficial', falhou_pela_ligacao: 'não conseguiu mandar uma mensagem pelo WhatsApp oficial',
  trocou_segredo: 'trocou o segredo de um aviso', reenviou: 'mandou um aviso de novo', desligou_sozinho: 'desligou um aviso que falhava há cinco dias', cortou: 'cortou uma chave de acesso',
  pediu_ajuda: 'pediu ajuda à Silvea', escreveu_ajuda: 'escreveu no pedido de ajuda', resolveu_ajuda: 'marcou o pedido de ajuda como resolvido',
  enfileirou: 'mandou emitir uma nota fiscal', descartou: 'descartou uma nota fiscal', voltou_sem_assinar: 'devolveu uma nota sem assinatura para emitir de novo', configurou: 'mudou os dados da nota fiscal',
};
/** O mesmo verbo em coisas diferentes, quando a frase montada não soaria como gente fala. */
const NA: Record<string, string> = { 'caixa.confirmou': 'confirmou um recebimento', 'caixa.devolveu': 'devolveu dinheiro', 'caixa.lancou': 'lançou no caixa', 'producao.lancou': 'lançou uma produção', 'compromisso.trocou': 'trocou dois horários de lugar', 'compromisso.marcou': 'marcou um horário', 'compromisso.cancelou': 'cancelou um horário', 'compromisso.confirmou': 'confirmou um horário', 'repasse.reabriu': 'reabriu o mês de repasse', 'paciente.criou': 'cadastrou um paciente', 'rdo.devolveu': 'trouxe de volta uma anotação do dia', 'rdo.tirou': 'tirou uma anotação do dia', 'recado.enviou': 'mandou um recado', 'recibo.emitiu': 'deu um recibo', 'nota.criou': 'começou uma nota fiscal', 'rdo.anotou': 'anotou no relatório do dia', 'contato.anotou': 'anotou na conversa com o contato', 'nota.recusada': 'recebeu a recusa de uma nota fiscal', 'nota.recolheu': 'tirou uma nota da fila', 'serie.cancelou': 'cancelou uma série de horários', 'serie.marcou': 'marcou uma série de horários', 'serie.mudou': 'mudou uma série de horários', 'ciclo.imprimiu': 'imprimiu etiquetas de um lote', 'clinica.imprimiu': 'imprimiu a pasta da vigilância',
  'resposta.recusou': 'recusou a sugestão de uma resposta', 'chave.criou': 'criou uma chave de acesso', 'aviso_fora.criou': 'criou um aviso para outro sistema', 'aviso_fora.mudou': 'mudou um aviso para outro sistema', 'aviso_fora.apagou': 'apagou um aviso para outro sistema', 'calendario.criou': 'criou um endereço de calendário', 'calendario.apagou': 'apagou um endereço de calendário', 'ligacao.ligou': 'ligou o WhatsApp oficial', 'ligacao.trocou': 'trocou os dados do WhatsApp oficial', 'ligacao.desligou': 'desligou o WhatsApp oficial',
  'aparelho.criou': 'cadastrou um aparelho', 'aparelho.mudou': 'mudou um aparelho', 'leitura.leu': 'registrou uma temperatura', 'leitura.corrigiu': 'corrigiu uma temperatura', 'ocorrencia.abriu': 'abriu uma ocorrência', 'ocorrencia.mudou': 'escreveu numa ocorrência', 'ocorrencia.conferiu': 'conferiu e fechou uma ocorrência', 'roteiro.criou': 'criou um roteiro', 'roteiro.mudou': 'mudou um roteiro', 'roteiro_respondido.respondeu': 'respondeu a um roteiro', 'papel_da_casa.guardou': 'registrou a validade de um papel', 'papel_da_casa.mudou': 'mudou a validade de um papel', 'ciclo.abriu': 'começou um lote de esterilização', 'ciclo.anotou': 'anotou o indicador de um lote', 'ciclo.liberou': 'liberou um lote de esterilização', 'ciclo.reprovou': 'reprovou um lote de esterilização', 'pacote.recolheu': 'recolheu um pacote esterilizado', 'uso_de_pacote.usou': 'registrou o uso de um pacote esterilizado' };
/** Verbos que o servidor escreve sem acento e valem para mais de uma coisa. */
const GERAL: Record<string, string> = { lancou: 'lançou dinheiro ou produção', confirmou: 'confirmou horário ou recebimento', marcou: 'marcou horário', enviou: 'enviou orçamento ou recado', emitiu: 'deu um recibo', recolheu: 'recolheu campanha ou nota', anotou: 'anotou no dia ou num contato', recusada: 'recebeu a recusa de uma nota fiscal' };
const COISA: Record<string, string> = { contato: 'um contato', profissional: 'quem atende', campanha: 'uma campanha', clube: 'um plano da clínica', rdo: 'o relatório do dia', sala: 'uma sala', equipamento: 'um equipamento', motivo: 'um motivo', frase: 'uma frase', recado: 'um recado', serie: 'uma série de horários', tipo: 'um tipo de atendimento', anexo: 'um arquivo', compromisso: 'o horário', paciente: 'a ficha', orcamento: 'um orçamento', canal: 'uma conversa', estoque: 'um item do estoque', mensagem: 'uma mensagem', regra: 'uma regra', tarefa: 'uma tarefa', ajuste: 'um ajuste', mural: 'um aviso do mural', caixa: 'um lançamento do caixa', repasse: 'um repasse', procedimento: 'um preço', convenio: 'um convênio', autorizacao: 'uma autorização', producao: 'uma produção', meta: 'uma meta', glosa: 'uma glosa', usuario: 'o acesso de alguém', modelo_documento: 'um modelo de documento', receita: 'uma receita', documento: 'um documento', bloqueio: 'um bloqueio', passagem: 'a passagem do dia', recibo: 'um recibo', nota: 'uma nota fiscal', tutor: 'um tutor', internacao: 'uma internação', plano_alimentar: 'um plano alimentar', alimento: 'um alimento', receita_de_cozinha: 'uma receita de cozinha' };
/** Verbo solto do servidor ("mudou", "criou") ganha a coisa. O que for novo ainda sai legível. */
export function frase(r: Pick<Registro, 'acao' | 'alvo'>): string {
  return NA[`${r.alvo}.${r.acao}`] ?? FEZ[r.acao] ?? `${r.acao.replaceAll('_', ' ')}${COISA[r.alvo] && !r.acao.includes('_') ? ` ${COISA[r.alvo]}` : ''}`;
}
/** As ações que já aconteceram, para escolher uma. O verbo solto vale para várias coisas, e o texto diz isso. */
export const escolhas = (acoes: string[]): { id: string; texto: string }[] =>
  acoes.map((a) => ({ id: a, texto: `Quem ${FEZ[a] ?? GERAL[a] ?? `${a.replaceAll('_', ' ')}${a.includes('_') ? '' : ' qualquer coisa'}`}` })).sort((a, b) => a.texto.localeCompare(b.texto, 'pt-BR'));
/** O que aparece ao lado: o paciente, ou o nome da coisa. Quem mexe em si mesmo não se repete. */
export const sobreO = (r: Pick<Registro, 'usuario' | 'alvo_nome' | 'paciente'>): string => r.paciente?.nome ?? (r.alvo_nome === r.usuario?.nome ? '' : (r.alvo_nome ?? ''));
/** Quem fez. Sem usuário, foi o paciente pelo celular, o link ou o próprio sistema. */
export const sujeito = (r: Pick<Registro, 'acao' | 'usuario'>): string => r.usuario?.nome ?? (r.acao.startsWith('paciente_') ? `O ${pal.dono}` : r.acao.startsWith('link_') ? 'O link' : 'O sistema');
export interface Linha { r: Registro; n: number; quem: string }
/** Dez vezes a mesma coisa em seguida contam uma história só. Entradas seguidas viram uma linha, com o nome de cada um. */
export function linhas(l: Registro[], dia: (r: Registro) => string): Linha[] {
  const s: (Linha & { nomes: string[] })[] = [];
  for (const r of l) {
    const u = s.at(-1);
    const entrou = r.acao === 'entrou' && u?.r.acao === 'entrou';
    if (u && dia(u.r) === dia(r) && (entrou || (u.r.acao === r.acao && u.r.alvo_id === r.alvo_id && u.r.usuario?.id === r.usuario?.id))) {
      u.n++;
      if (!u.nomes.includes(sujeito(r))) u.nomes.push(sujeito(r));
    } else s.push({ r, n: 1, quem: '', nomes: [sujeito(r)] });
  }
  return s.map(({ r, n, nomes }) => ({ r, n, quem: nomes.length < 2 ? nomes[0]! : nomes.length < 4 ? `${nomes.slice(0, -1).join(', ')} e ${nomes.at(-1)}` : `${nomes.slice(0, 2).join(', ')} e mais ${nomes.length - 2}` }));
}
export type Tipo = 'saude' | 'agenda' | 'dinheiro' | 'acesso' | 'ajuste' | 'rotina';
export const TIPOS: { v: Tipo; t: string }[] = [{ v: 'saude', t: 'prontuário e receitas' }, { v: 'agenda', t: 'agenda e ficha' }, { v: 'dinheiro', t: 'dinheiro' }, { v: 'acesso', t: 'entradas e acessos' }, { v: 'ajuste', t: 'ajustes da clínica' }, { v: 'rotina', t: 'rotina da equipe' }];
export function tipo(r: Pick<Registro, 'acao' | 'alvo'>): Tipo {
  if (r.alvo === 'usuario') return 'acesso';
  if (/prontuario|alergia|receita|infusao|arcada|atendimento|conversa|avaliacao|vacina|tratamento|_sessao|sigilosa|aplicacao/.test(r.acao) || ['receita', 'infusao', 'atendimento', 'documento', 'link', 'internacao', 'plano_alimentar', 'alimento'].includes(r.alvo)) return 'saude';
  if (['orcamento', 'caixa', 'repasse', 'procedimento', 'convenio', 'autorizacao', 'producao', 'glosa', 'meta', 'guia', 'recibo', 'nota'].includes(r.alvo)) return 'dinheiro';
  if (['clinica', 'modulo', 'regra', 'ajuste', 'chave', 'aviso_fora', 'calendario', 'ligacao', 'modelo_documento', 'horario', 'feriado', 'ia'].includes(r.alvo)) return 'ajuste';
  if (['canal', 'estoque', 'mensagem', 'tarefa', 'mural', 'passagem', 'opiniao', 'relatorio', 'aparelho', 'leitura', 'ocorrencia', 'roteiro', 'roteiro_respondido', 'papel_da_casa', 'ciclo', 'pacote', 'uso_de_pacote'].includes(r.alvo)) return 'rotina';
  return 'agenda';
}
/** O que merece um segundo olhar, e por quê. São lembretes: quase sempre há uma boa explicação. */
export function olhar(r: Pick<Registro, 'acao' | 'alvo' | 'detalhe'>, minuto: number): string | null {
  if (/^(baixou|levou)/.test(r.acao)) return 'Saiu do sistema em planilha';
  if (/^(cancelou|suspendeu)_/.test(r.acao)) return 'Foi cancelado depois de assinado';
  if (r.acao === 'retirou_alergia') return 'Alergia a menos no prontuário';
  if (r.acao === 'link_encerrado_por_erros') return 'Alguém errou a data cinco vezes';
  if (/estorn/.test(r.acao) || (r.alvo === 'caixa' && r.acao === 'devolveu')) return 'Dinheiro que voltou';
  if (r.acao === 'deu_senha') return 'Senha dada por outra pessoa';
  if (r.alvo === 'usuario' && /^(mudou|criou)/.test(r.acao)) return 'Mudou quem pode o quê';
  if ((r.acao === 'leu_prontuario' || r.acao === 'entrou') && (minuto < 360 || minuto >= 1320)) return 'Fora do horário';
  return null;
}
const CAMPO: Record<string, string> = { aparelho: 'Aparelho', de: 'De', para: 'Para', motivo: 'Motivo', nome: 'Nome', chave: 'O quê', situacao: 'Situação', quantidade: 'Quantidade', tipo: 'Tipo', finalidade: 'Assunto', aceita: 'Aceitou', avisos: 'Avisos', substancia: 'Substância', cargo: 'Cargo', texto: 'Texto', assunto: 'Assunto', de_min: 'De', ate_min: 'Até', valor: 'Valor', total: 'Total', mes: 'Mês', campos: 'Campos' };
/** O detalhe em pares legíveis. Números de identificação não ajudam ninguém e ficam de fora. */
export function detalhes(d: Registro['detalhe']): { nome: string; valor: string }[] {
  const min = (v: unknown): string => (typeof v === 'number' ? hora(v) : '');
  const diz = (v: unknown): string => (v === true ? 'sim' : v === false ? 'não' : v === null || v === '' ? 'vazio' : Array.isArray(v) ? v.map(diz).filter(Boolean).join(', ') : typeof v === 'object' ? 'de_min' in v && 'ate_min' in v ? `${'dia' in v && typeof v.dia === 'number' ? `${SEMANA[v.dia]} ` : ''}das ${min(v.de_min)} às ${min(v.ate_min)}` : Object.entries(v as object).map(([k, x]) => `${(CAMPO[k] ?? k.replaceAll('_', ' ')).toLowerCase()} ${diz(x)}`).join(', ') : String(v));
  return Object.entries(d ?? {})
    .filter(([k, v]) => !/(^|_)id$|^versao$/.test(k) && !/^[0-9a-f]{8}-[0-9a-f]{4}-/.test(String(v)) && !(Array.isArray(v) && !v.length))
    .map(([k, v]) => ({ nome: CAMPO[k] ?? (k[0]!.toUpperCase() + k.slice(1)).replaceAll('_', ' '), valor: /_min$/.test(k) && typeof v === 'number' ? hora(v) : diz(v) }));
}
