import type { OrigemErro } from './console';

/**
 * O registro técnico em palavras de gente: o que é, o que a clínica sente, o que fazer e aonde ir.
 * O texto técnico continua inteiro logo abaixo, para quem conserta.
 */
export interface Explicado {
  /** O que é, numa frase curta. É o título na lista. */
  t: string;
  /** O que a clínica sente. */
  efeito: string;
  faz: string;
  /** O botão que leva aonde se resolve. */
  ir?: { t: string; h: string };
  /** `agora` mexe com dinheiro ou acesso. `nosso` é defeito para consertar. `passa` se resolve sozinho. */
  tom: 'agora' | 'nosso' | 'passa';
}
type Regra = [RegExp, Explicado];

const STRIPE = { t: 'Abrir a conta do Stripe', h: 'provedores' };
const CORREIO = { t: 'Abrir a conta de e-mail', h: 'provedores' };
const ASSINATURAS = { t: 'Ver as assinaturas', h: 'assinaturas' };
const MANDA = 'É defeito nosso, e não da clínica. Copie tudo e mande para quem conserta.';
const SOZINHA = 'Nada agora. A Silvea tenta de novo sozinha. Se continuar por horas, olhe se o serviço de lá está no ar.';

/** Por que quem cobra não respondeu. O motivo vem depois do que não andou. */
const COBRANCA: Regra[] = [
  [/falta permissão nela/, { t: 'Falta permissão na chave do Stripe', efeito: 'A Silvea não consegue cobrar, trocar plano nem saber quem pagou. As clínicas continuam usando o sistema.', faz: 'No Stripe, abra a chave restrita e libere as permissões que faltam. Aqui, toque em Provar para conferir.', ir: STRIPE, tom: 'agora' }],
  [/a chave não serve/, { t: 'O Stripe recusou a nossa chave', efeito: 'Nenhuma clínica nova consegue pagar, e a Silvea não sabe quem pagou. As que já usam continuam usando.', faz: 'Crie outra chave no Stripe e troque aqui.', ir: STRIPE, tom: 'agora' }],
  [/portal do cliente não deixa cancelar/, { t: 'No Stripe, a clínica não consegue cancelar sozinha', efeito: 'Os termos prometem que ela cancela quando quiser, pela página do Stripe.', faz: 'No Stripe, abra as configurações do portal do cliente e ligue o cancelamento, no fim do período pago. Aqui, toque em Provar.', ir: STRIPE, tom: 'agora' }],
  [/portal do cliente cancela na hora/, { t: 'No Stripe, cancelar para na hora', efeito: 'A clínica que cancela perderia o mês que já pagou.', faz: 'No Stripe, abra as configurações do portal do cliente e escolha cancelar no fim do período. Aqui, toque em Provar.', ir: STRIPE, tom: 'agora' }],
  [/falta cadastrar o endereço dos avisos/, { t: 'O Stripe não sabe onde avisar a Silvea', efeito: 'Pagamento, falta e devolução demoram a aparecer, porque a Silvea precisa perguntar.', faz: 'No Stripe, em Webhooks, cadastre o endereço que está aqui embaixo. Depois cole o segredo dele em Trocar.', ir: STRIPE, tom: 'agora' }],
  [/endereço dos avisos está desligado/, { t: 'O Stripe parou de avisar a Silvea', efeito: 'Pagamento, falta e devolução demoram a aparecer, porque a Silvea precisa perguntar.', faz: 'No Stripe, em Webhooks, ligue de novo o endereço que está aqui embaixo.', ir: STRIPE, tom: 'agora' }],
  [/falta marcar no endereço dos avisos/, { t: 'O Stripe avisa só uma parte', efeito: 'O que não está marcado lá demora a aparecer aqui.', faz: 'No Stripe, em Webhooks, abra o endereço e marque os avisos que o registro diz. Aqui, toque em Provar.', ir: STRIPE, tom: 'agora' }],
  [/não aceitou a devolução|não tem pagamento para devolver/, { t: 'O dinheiro não voltou para a clínica', efeito: 'A cobrança já parou, e a pessoa ainda não recebeu de volta.', faz: 'Abra o pagamento no Stripe e veja o motivo. Se o cartão não aceita, combine um Pix com a pessoa.', ir: ASSINATURAS, tom: 'agora' }],
  [/portal do cliente/, { t: 'Falta salvar o portal do cliente no Stripe', efeito: 'A clínica não consegue trocar o cartão nem ver os recibos pela Silvea.', faz: 'No Stripe, abra as configurações do portal do cliente e salve uma vez. Aqui, toque em Provar para conferir.', ir: STRIPE, tom: 'agora' }],
  [/plano está sem preço/, { t: 'A clínica quis pagar um plano sem preço', efeito: 'Ela não conseguiu assinar.', faz: 'Ponha o preço no plano.', ir: { t: 'Abrir os planos', h: 'planos' }, tom: 'agora' }],
  [/demorou a responder|caiu|com problema agora|daqui a pouco|a tempo/, { t: 'O Stripe não respondeu', efeito: 'A resposta sobre o pagamento atrasa. Nada é cobrado duas vezes, e ninguém perde o acesso.', faz: SOZINHA, ir: ASSINATURAS, tom: 'passa' }],
  [/recusou o pedido|outros dados|não tem o que foi pedido|deu para ler|veio sem um campo|não é do Stripe/, { t: 'O Stripe não aceitou o que a Silvea pediu', efeito: 'O pagamento ou a troca de plano dessa clínica não andou. Nada foi cobrado a mais.', faz: `${MANDA} Enquanto isso, a mensalidade pode ser marcada à mão.`, ir: ASSINATURAS, tom: 'agora' }],
];
const NAO_COBROU: Explicado = { t: 'A conversa com o Stripe falhou', efeito: 'A Silvea pode não saber ainda se essa clínica pagou. O acesso dela continua.', faz: 'Veja a situação da clínica em Assinaturas e toque em Conferir agora.', ir: ASSINATURAS, tom: 'agora' };

const DO_BANCO: Regra[] = [
  [/demorou demais e parou/, { t: 'Uma busca demorou demais e foi cortada', efeito: 'Quem pediu viu um recado de falha e precisou tentar de novo. Nada se perdeu.', faz: MANDA, tom: 'nosso' }],
  [/travaram|ao mesmo tempo|linha presa/, { t: 'Duas pessoas gravaram a mesma coisa no mesmo instante', efeito: 'Uma delas viu um recado de falha e precisou tentar de novo. Nada ficou pela metade.', faz: `Uma vez ou outra, nada. Se repete todo dia, copie tudo e mande para quem conserta.`, tom: 'passa' }],
  [/disco cheio/, { t: 'O disco do servidor encheu', efeito: 'Nenhuma clínica consegue salvar.', faz: 'Libere espaço no servidor agora.', ir: { t: 'Ver o servidor', h: 'estrutura' }, tom: 'agora' }],
  [/sem conexão livre|sem recurso/, { t: 'O banco ficou sem lugar para mais um pedido', efeito: 'Algumas telas demoraram ou pediram para tentar de novo.', faz: 'Se foi um pico, passa sozinho. Se continua, veja a folga do banco.', ir: { t: 'Ver o servidor', h: 'estrutura' }, tom: 'agora' }],
  [/caiu a conexão|sem conexão|fechando ou reiniciando|grupo fechado/, { t: 'O servidor perdeu o banco por um instante', efeito: 'Quem salvou naquela hora viu um recado de falha. Nada ficou pela metade.', faz: 'Nada, se foi junto de uma atualização. Se continua, veja se o banco está no ar.', ir: { t: 'Ver o servidor', h: 'estrutura' }, tom: 'passa' }],
  [/./, { t: 'O servidor não conseguiu ler ou gravar', efeito: 'Quem pediu viu "Algo falhou aqui. Nada foi salvo", e nada ficou pela metade.', faz: MANDA, tom: 'nosso' }],
];

/** O que roda sozinho. A frase de fora é a do registro, e o motivo vem depois dos dois pontos. */
const TAREFAS: Regra[] = [
  [/^slow /, { t: 'Uma busca no banco demorou', efeito: 'A resposta chegou, só que devagar. Ninguém perdeu nada.', faz: 'Nada agora. Fica anotado para quem conserta deixar mais rápido.', tom: 'passa' }],
  [/^(quem cobra não respondeu direito|a página de pagamento não abriu|a troca de plano foi recusada|não se sabe se a troca de plano valeu)/, NAO_COBROU],
  [/^os prazos da venda não andaram/, { t: 'Os prazos da venda não andaram', efeito: 'Aumento de preço no dia marcado, ou endereço de quem nunca pagou, fica para a próxima volta.', faz: 'A Silvea tenta de novo sozinha. Se repete, copie tudo e mande para quem conserta.', tom: 'nosso' }],
  [/^a assinatura não foi conferida/, { t: 'A Silvea não conseguiu conferir uma assinatura', efeito: 'Pode demorar para aparecer que essa clínica pagou. O acesso dela continua.', faz: MANDA, ir: ASSINATURAS, tom: 'agora' }],
  [/^(a cobrança não andou|o aviso da cobrança não foi guardado)/, { t: 'A cobrança das clínicas parou de andar', efeito: 'Pagamento novo demora a aparecer. Nada é cobrado duas vezes, e ninguém perde o acesso.', faz: 'A Silvea tenta de novo a cada minuto. Se continuar, copie tudo e mande para quem conserta.', ir: ASSINATURAS, tom: 'agora' }],
  [/^o convite não saiu por e-mail|^o e-mail do convite/, { t: 'Um convite não saiu por e-mail', efeito: 'Quem ia abrir a clínica não recebeu o link.', faz: 'Mande o link por WhatsApp, em Abertura, e confira a conta de e-mail.', ir: CORREIO, tom: 'agora' }],
  [/^(o e-mail não saiu|o aviso não saiu|o correio não andou|o aviso não montou|os avisos do dia|o e-mail saiu e não)/, { t: 'Um e-mail não saiu', efeito: 'Alguém ficou sem o link da senha, o código ou o aviso que esperava.', faz: 'Confira a conta de e-mail e toque em Provar. A Silvea tenta mandar de novo sozinha.', ir: CORREIO, tom: 'agora' }],
  [/^(a nota não andou|a fila das notas)/, { t: 'Uma nota fiscal ficou esperando', efeito: 'A nota da clínica demora a sair. O dinheiro dela já está anotado.', faz: 'A Silvea tenta de novo sozinha. Se repete, copie tudo e mande para quem conserta.', tom: 'nosso' }],
  [/^(a IA não respondeu|chamada de IA|o que a IA respondeu|o ouvido|o que foi ouvido)/, { t: 'O Assistente ou o ditado não respondeu', efeito: 'A pessoa precisou escrever à mão ou tentar de novo. O prontuário não perdeu nada.', faz: 'Uma vez ou outra, nada. Se todos reclamam, pare a ligação até voltar.', ir: { t: 'Ver as ligações', h: 'ligacoes' }, tom: 'passa' }],
  [/^(uma ligação não andou|a fila dos avisos|o registro das ligações|o erro da API)/, { t: 'Uma ligação com outro sistema falhou', efeito: 'O outro sistema da clínica fica sem a novidade até a próxima tentativa.', faz: SOZINHA, ir: { t: 'Ver as ligações', h: 'ligacoes' }, tom: 'passa' }],
  [/^o segredo do WhatsApp/, { t: 'O WhatsApp de uma clínica não abriu', efeito: 'As mensagens dela não saem.', faz: 'Peça para a clínica conferir o WhatsApp em Ligações, no sistema dela.', ir: { t: 'Ver as ligações', h: 'ligacoes' }, tom: 'agora' }],
  [/^(o banco da clínica|o Mercado Pago|a pergunta ao banco|a fila das perguntas)/, { t: 'O Pix de uma clínica não respondeu', efeito: 'O código do Pix pode não ter saído na hora de cobrar um paciente. A clínica pode receber de outro jeito.', faz: 'Se repete na mesma clínica, peça para ela conferir o banco em Ligações.', ir: { t: 'Ver as ligações', h: 'ligacoes' }, tom: 'passa' }],
  [/^(as rotinas|a rotina)/, { t: 'As rotinas de uma clínica não rodaram', efeito: 'Lembretes e tarefas automáticas dela atrasam.', faz: 'A Silvea tenta de novo sozinha. Se repete, copie tudo e mande para quem conserta.', tom: 'nosso' }],
  [/^registro de prontuário não confere com o selo/, { t: 'Um prontuário encerrado não confere com o que foi assinado', efeito: 'O texto guardado de um registro desta clínica mudou por fora do sistema depois de encerrado.', faz: 'Copie tudo e mande agora para quem conserta. Não apague nem volte cópia antes de olharem.', tom: 'agora' }],
  [/^a conferência dos prontuários parou/, { t: 'A conferência dos prontuários encerrados não terminou', efeito: 'Nenhuma clínica sente. A conferência de hoje ficou para a próxima volta.', faz: 'A Silvea tenta de novo a cada hora. Se repete, copie tudo e mande para quem conserta.', tom: 'passa' }],
  [/^os feriados não fecharam/, { t: 'Os feriados do ano não entraram na agenda de uma clínica', efeito: 'Nos feriados nacionais, a agenda dela continua aberta. Nada do que está marcado mudou.', faz: 'A Silvea tenta de novo a cada hora. Se repete, copie tudo e mande para quem conserta.', tom: 'nosso' }],
  [/^(o dia não fechou|não deu para fechar o dia)/, { t: 'O resumo do dia de uma clínica não fechou', efeito: 'O relatório do dia dela demora a aparecer.', faz: 'A Silvea tenta de novo a cada cinco minutos.', tom: 'passa' }],
  [/^(lote da importação|importação parou|lote da mudança|a mudança parou)/, { t: 'A mudança de um sistema antigo parou no meio', efeito: 'Parte do que a clínica trouxe ainda não entrou. Nada foi apagado.', faz: 'Avise a clínica que você está olhando, copie tudo e mande para quem conserta.', ir: { t: 'Ver quem está chegando', h: 'implantacao' }, tom: 'agora' }],
  [/^o site ficou com o último preço/, { t: 'O site não leu os planos do painel', efeito: 'O site continua no ar com os planos e os preços da última leitura. Mudança de agora demora a aparecer lá.', faz: 'A Silvea tenta de novo sozinha. Se continuar, abra o site e confira os preços.', ir: { t: 'Abrir os planos', h: 'planos' }, tom: 'passa' }],
  [/^o arquivo da clínica saiu pela metade/, { t: 'A cópia que uma clínica baixou veio incompleta', efeito: 'Quem baixou precisa baixar de novo.', faz: MANDA, tom: 'nosso' }],
  [/^(o prestador do certificado|a lista de certificados cancelados)/, { t: 'O certificado em nuvem demorou ou não respondeu', efeito: 'Quem assina pelo celular esperou mais, ou leu que nada foi assinado e pôde escolher o papel.', faz: 'Uma vez ou outra, nada. Se repete, veja no cartão Certificado em nuvem qual prestador é, e fale com ele.', ir: { t: 'Ver os prestadores', h: 'provedores' }, tom: 'passa' }],
  [/^papel do lote/, { t: 'Um documento de vários não saiu', efeito: 'A pessoa viu qual faltou e pode tentar só ele.', faz: MANDA, tom: 'nosso' }],
  [/^(a |o )?(espera do vídeo|não deu para fechar os vídeos)|vídeos esquecidos/, { t: 'O atendimento por vídeo teve um tropeço', efeito: 'Alguém pode ter esperado mais para entrar na chamada.', faz: MANDA, tom: 'nosso' }],
  [/^duas gravações se esbarraram/, { t: 'Duas pessoas gravaram a mesma coisa no mesmo instante', efeito: 'Uma delas viu o pedido para tentar de novo em instantes. Nada ficou pela metade.', faz: 'Uma vez ou outra, nada. Se repete todo dia, copie tudo e mande para quem conserta.', tom: 'passa' }],
  [/^(parou de ouvir o banco|evento que não deu|aviso sem leitura|passo sem cabeçalho)/, { t: 'As telas pararam de se atualizar sozinhas por um instante', efeito: 'A agenda aberta pode ter demorado a mostrar uma novidade.', faz: 'Nada. A Silvea se liga de novo sozinha.', tom: 'passa' }],
  [/^não deu para (guardar|anotar|fechar as contas|procurar|ligar os chamados|limpar|conferir|apagar)/, { t: 'Uma conta deste painel atrasou', efeito: 'Nenhuma clínica sente. Os números daqui podem ficar parados por alguns minutos.', faz: SOZINHA.replace(' Se continuar por horas, olhe se o serviço de lá está no ar.', ''), tom: 'passa' }],
  [/error sending request|connection closed|timed out|dns error/, { t: 'Um serviço de fora não atendeu', efeito: 'O que dependia dele espera a próxima tentativa.', faz: SOZINHA, tom: 'passa' }],
  [/./, { t: 'Uma tarefa que roda sozinha falhou', efeito: 'O que ela fazia espera a próxima tentativa. As telas das clínicas continuam no ar.', faz: MANDA, tom: 'nosso' }],
];

const TELAS: Regra[] = [
  [/dynamically imported|module script failed|error loading dynamically|Unable to preload|ChunkLoad/i, { t: 'Uma tela não terminou de abrir', efeito: 'A internet da pessoa caiu ou a Silvea mudou de versão naquela hora. Ao abrir de novo, funciona.', faz: 'Nada, se foi perto de uma atualização. Se continua, veja se o site está no ar.', tom: 'passa' }],
  [/Failed to fetch|NetworkError|Load failed|network/i, { t: 'A internet de alguém caiu', efeito: 'A tela não carregou naquela hora. Nada foi salvo pela metade.', faz: 'Nada. É a conexão da pessoa.', tom: 'passa' }],
  [/NotAllowedError|SecurityError/, { t: 'O navegador não deixou usar algo do aparelho', efeito: 'O microfone, a câmera ou copiar não funcionou para essa pessoa.', faz: 'Se a clínica reclamar, peça para liberar no cadeado ao lado do endereço do site.', tom: 'passa' }],
  [/NotFoundError|NotReadableError|OverconstrainedError/, { t: 'O aparelho não tinha o que a tela pediu', efeito: 'O microfone ou a câmera não foi achado, ou estava em uso por outro programa.', faz: 'Se a clínica reclamar, peça para ligar o aparelho e fechar o outro programa.', tom: 'passa' }],
  [/QuotaExceeded/, { t: 'O aparelho de alguém está sem espaço', efeito: 'A Silvea não consegue guardar rascunho nele.', faz: 'Se a clínica reclamar, peça para liberar espaço no aparelho.', tom: 'passa' }],
  [/^(TypeError|RangeError|ReferenceError|SyntaxError)/, { t: 'Uma tela quebrou', efeito: 'A pessoa viu a tela parar e precisou abrir de novo. O que já estava salvo continua salvo.', faz: MANDA, tom: 'nosso' }],
  [/./, { t: 'Uma tela parou de funcionar', efeito: 'A pessoa precisou abrir de novo. O que já estava salvo continua salvo.', faz: MANDA, tom: 'nosso' }],
];
const SERVIDOR: Explicado = { t: 'Um pedido falhou no servidor', efeito: 'Quem pediu viu "Algo falhou aqui. Nada foi salvo", e nada ficou pela metade.', faz: MANDA, tom: 'nosso' };

const acha = (l: Regra[], t: string): Explicado | undefined => l.find(([r]) => r.test(t))?.[1];

export function explica(e: { origem: OrigemErro | string; titulo: string; onde: string }): Explicado {
  if (e.origem === 'tela') return acha(TELAS, e.titulo)!;
  if (e.origem === 'servidor') return e.titulo.startsWith('Banco: ') ? acha(DO_BANCO, e.titulo)! : SERVIDOR;
  const x = acha(TAREFAS, e.titulo)!;
  return x === NAO_COBROU ? (acha(COBRANCA, e.titulo) ?? x) : x;
}
/** O motivo que ficou guardado na assinatura, ou na conta do Stripe, sem o resto da frase. */
export const daCobranca = (porque: string | null | undefined): Explicado => acha(COBRANCA, porque ?? '') ?? NAO_COBROU;
/** Se a frase tem explicação própria. A geral serve para o que ninguém previu. */
export const conhecido = (titulo: string): boolean => TAREFAS.findIndex(([r]) => r.test(titulo)) < TAREFAS.length - 1;

/** A tela da clínica pelo primeiro pedaço do caminho. O que não está aqui aparece como veio. */
const LUGARES: Record<string, string> = {
  agenda: 'na Agenda', agendamentos: 'na Agenda', hoje: 'no Hoje', pacientes: 'em Pacientes', atendimento: 'no atendimento', atendimentos: 'no atendimento', exames: 'nos exames', documentos: 'nos documentos',
  estoque: 'no Estoque', caixa: 'no Caixa', recibos: 'nos recibos', notas: 'nas notas fiscais', relatorios: 'nos relatórios', financeiro: 'no Financeiro', entrar: 'ao entrar', ajuda: 'na Ajuda', convenios: 'nos convênios',
  vacinas: 'nas vacinas', video: 'no vídeo', ia: 'no Assistente', assistente: 'no Assistente', assinatura: 'em Meu plano', importar: 'ao trazer dados', equipe: 'na Equipe', config: 'em Configurações', abertura: 'ao abrir uma clínica',
  plataforma: 'neste painel', receita: 'na receita', orcamentos: 'nos orçamentos', precos: 'nos preços',
};
export function ondeFoi(e: { origem: string; onde: string }): string {
  if (e.origem === 'tarefa') return '';
  const caminho = e.onde.includes(' ') ? e.onde.slice(e.onde.indexOf(' ') + 1) : e.onde;
  return LUGARES[caminho.replace(/^\//, '').split('/')[0] ?? ''] ?? '';
}
/** `Uma tela quebrou, na Agenda`. */
export const tituloDe = (e: { origem: string; titulo: string; onde: string }): string => [explica(e).t, ondeFoi(e)].filter(Boolean).join(', ');
