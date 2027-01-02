import { EXAMES, QUAL } from '../atendimento/pedido';
import type { Forma } from '../dinheiro/tipos';
import { leReais } from '../nucleo/dinheiro';
import { alta, diaCurto, diaDaSemana, SEMANA, somaDias } from '../nucleo/tempo';
import { semAcento } from '../nucleo/texto';
import type { Cargo, Centavos, Dia, Id, Permissao } from '../nucleo/tipos';
import { conhece, leFrase, naoLidos } from '../receita/separa';
import { emenda } from './emenda';
import { arruma, plano, Riscada } from './frase';
import { quandoDito, type Dito, type Tempo } from './quando';
import { DO_TEMPO, pesa, VAZIAS } from './vazias';

/**
 * O pedido em português vira uma fila de passos que o sistema já sabe fazer. É por regras: nada sai do navegador,
 * a mesma frase dá sempre os mesmos passos, e o que ficou de fora volta em `sobrou`, para a tela dizer. Na dúvida,
 * não entende: um pedido perdido custa um toque, um pedido errado custa a confiança.
 */
export type Faz =
  | 'receita' | 'atestado' | 'exame' | 'encaminha' | 'marcar' | 'remarcar' | 'desmarcar' | 'volta' | 'bloquear'
  | 'receber' | 'pix' | 'despesa' | 'recado' | 'tarefa' | 'baixa' | 'mensagem' | 'ficha' | 'imprimir' | 'atraso'
  | 'chegou' | 'faltou' | 'confirmou' | 'espera' | 'cadastra';
export type ParaQuem = { id: Id; nome: string } | { cargo: Cargo; nome: string } | { todos: true; nome: string };
export interface RemedioDito { nome: string; como: string; trecho: string }
export interface Passo extends Tempo {
  faz: Faz;
  /** O pedaço da frase que virou este passo. */
  frase: string;
  quem?: Dito<string>;
  /** "Para ela", "esse paciente": quem está aberto na tela. */
  dela?: Dito<true>;
  prof?: Dito<Id>;
  /** O nome de quem atende, ou da equipe, que não é de ninguém daqui, ou é de mais de um: a tela pergunta qual. */
  qual?: Dito<string>;
  tipo?: Dito<Id>;
  encaixe?: Dito<true>;
  /** Ao mudar de horário: onde a pessoa está hoje. */
  era?: Dito<{ dia: Dia | null; hora: number | null }>;
  /** "No mesmo horário": muda o dia, e a hora fica a que já era. */
  mesma?: Dito<true>;
  /** "Cancela tudo de amanhã": fecha o dia, e quem já está marcado continua até alguém desmarcar. */
  tudo?: Dito<true>;
  /** A clínica inteira, e não a agenda de uma pessoa. */
  todos?: Dito<true>;
  remedios?: RemedioDito[];
  /** A última receita dela, de novo. */
  repete?: Dito<true>;
  papel?: 'comparecimento';
  dias?: Dito<number>;
  exames?: Dito<string>;
  area?: Dito<string>;
  motivo?: Dito<string>;
  valor?: Dito<Centavos>;
  forma?: Dito<Forma>;
  vezes?: Dito<number>;
  /** "Todo dia 10", "todo mês": a mesma conta se repete, e não se divide. */
  mensal?: Dito<true>;
  /** "De manhã", "às terças": quando quem espera por vaga pode vir. */
  pode?: Dito<string>;
  /** O telefone dito junto do nome de quem se cadastra. */
  fone?: Dito<string>;
  /** Quem vai chegar depois da hora: o recado é para quem atende, e o texto sai da agenda. */
  atrasa?: Dito<true>;
  /** Mais cedo ou mais tarde, no mesmo dia, sem dizer a hora. */
  puxa?: Dito<'cedo' | 'tarde'>;
  para?: Dito<ParaQuem>;
  texto?: Dito<string>;
  item?: Dito<string>;
  quantidade?: Dito<number>;
  minutos?: Dito<number>;
  /** "Me lembra", "não esquece": sem o dia e a hora, não há quando lembrar. */
  lembra?: Dito<true>;
  /** "Para o Pedro e para o Caio": o mesmo pedido, para mais alguém. */
  mais?: string;
  /** O que a frase disse e nenhuma regra usou. */
  sobrou?: string;
  /** Quem pede não faz isto: o pedido segue como tarefa para quem faz. */
  vira?: Faz;
}
export interface Contexto {
  hoje: Dia;
  minuto: number;
  pode: (p: Permissao) => boolean;
  tem: (modulo: string) => boolean;
  /** A profissão receita remédio, pede exame. */
  receita: boolean;
  exame: boolean;
  /** Tem atestado, e se ele afasta por dias. Sem dizer, tem os dois, como na medicina. */
  atesta?: 'dias' | 'texto' | false;
  /** Quem fala atende: tem agenda e assina. */
  eu: { id: Id; profissional_id: Id | null };
  sozinho: boolean;
  equipe: { id: Id; nome: string; cargo: Cargo | null }[];
  profissionais: { id: Id; nome: string }[];
  tipos: { id: Id; nome: string; especialidade?: string | null | undefined }[];
}

const LEAD = /^(?:(?:e|ai|entao|oi|ola|ei|por favor|silvea|agora|depois|tambem|mais|ja|me|eu|a gente|pode|poderia|consegue|precis(?:o|ar)(?: de)?|ve (?=um)|precisamos(?: de)?|quero|queria|gostaria de|vamos|vou|tem que|temos que|tenho que|faz(?:er)?|faca|gera|gerar|gere|cria|criar|crie|emite|emitir|emita|prepara|preparar|abre (?=um|uma)|novo|nova|um|uma|o|a|os|as|fazendo|favor)(?=[ ,:])[ ,:]*)+/;
const semLead = (t: string): number => LEAD.exec(t)?.[0].length ?? 0;

const ESPECIAL = '\\w*(?:ologista|ologia|iatra|iatria)|\\w+ologo|\\w+ologa|cardio|dermato|fisio(?:terapia|terapeuta)?|nutri(?:cionista|cao)?|psico|dentista|ortodontista|ortopedista|ortopedia|endocrino|gastro|neuro|oftalmo|otorrino|oculista|cirurgia\\w*|cirurgiao|fono(?:audiologa|audiologo|audiologia)?|terapia ocupacional|pronto[- ]socorro|clinica medica|clinico geral';
const ESPECIE = new RegExp(`\\b(?:para |pra |pro |ao |a |com |de |da |do )?(?:o |a |um |uma )?(?:medico |dra?\\.? )?((?:${ESPECIAL})(?: (?:vascular|pediatric[ao]|infantil|plastica|geral|esportiv[ao]))?)\\b`);
const UN = 'mg|mcg|g|ui|ml|gotas?|%';
const DOSE = 'comprimidos?|cps?|cpr|capsulas?|caps|gotas?|ml|jatos?|ampolas?|saches?|colher(?:es)?|adesivos?|puffs?';
/** Remédio escrito sem verbo: nome, tamanho e o jeito de tomar. */
const REMEDIO = new RegExp(`^(?!(?:us|gast|tir|baix|tom|peg|compr)(?:ei|ou|a|ar|amos)\\b|(?:mant|suspen|aument|reduz|diminu|troc|beb|agua|dieta|dose|evit|continu|paciente|refere|quer|precis|pediu))[a-z][a-z-]{3,}(?: (?!de |por )[a-z]+){0,2},? (?:\\d[\\d.,]* ?(?:${UN})(?:\\/\\d* ?ml)?|(?:\\d+|uma?|mei[ao]) ?(?:${DOSE})\\b|(?:passar|aplicar|pingar)\\b).*(?:\\d+ em \\d+|\\d+\\/\\d+|vez|\\dx| dia|se (?:dor|tiver|precis|febre)|continu|noite|manha|deitar|jejum|semanas?\\b|${DOSE.replace(/\|ml/, '')})`);
const REMEDIO_CURTO = /^[a-z][a-z-]{4,} \d{2,4} (?:de )?\d+ ?(?:em|\/) ?\d+/;

/** "Cancela tudo de amanhã", "desmarca todo mundo da sexta à tarde", "limpa a agenda de hoje". */
const TUDO = /^(?:(?:desmarc(?:a|ar|que)|cancel(?:a|ar|e)) (?:(?:tudo|todo mundo|todos|todas|geral)\b(?: (?:os |as )?(?:pacientes|horarios|consultas|sessoes)\b)?|(?:a )?(?:minha )?agenda\b(?: toda| inteira)?)|limp(?:a|ar|e) (?:a |minha |toda )*agenda\b)/;
/** "A Teresa ligou e não vem mais", "o Caio não vem amanhã": o recado de quem desistiu é pedido para desmarcar. */
const AVISOU = '(?:ligou|avisou|mandou (?:mensagem|whats\\w*|zap|recado)|escreveu|disse|falou)(?: aqui| agora| hoje| cedo)*';
const NAO_VEM = new RegExp(`\\b(?:(?:${AVISOU}|(?:esta |ta )?(?:dizendo|avisando|falando))[ ,]+(?:(?:e|que|dizendo|avisando|falando) )*(?:el[ae] )?)*nao (?:vem|vira|vai (?:poder |conseguir )?vir|(?:pode|consegue) vir|vai mais)(?: mais)?\\b`);
const DE_QUEM_NAO_VEM = new RegExp(`^(?!(?:se|quem|ninguem|quando|talvez|acho|sera|que|ligou|avisou|mandou|escreveu|disse|falou)\\b)(?:[a-z]+ ){1,5}?(?=${NAO_VEM.source.slice(2)})`);

/** O que chega ou falta e não é gente: "o exame chegou", "faltou luz". */
const COISA = 'quem|ninguem|alguem|eu|nos|gente|todo|toda|todos|todas|pessoal|equipe|exames?|resultados?|laudos?|materia\\w*|encomendas?|pedidos?|notas?|guias?|correio|remedios?|vacinas?|luvas?|dinheiro|pix|pagamentos?|boletos?|contas?|luz|agua|internet|sistema|dia|hora|semana|mes|fim|falta|fornecedor|motoboy|tecnico|se|que|quando|nao|talvez|acho|sera|e|mas|porque|pois|convenio|consultas?|sessao|sessoes|visitas?|horarios?|presencas?|agenda|quant[oa]s';
/** "A Nair", "dona Rosa", "a Teresa ligou e": de quem é o que a frase conta. */
const DELA = `^(?:(?:dona|seu|sr|sra) )?(?:(?!(?:${COISA})\\b)[a-z]+ ){1,5}?(?:${AVISOU}[ ,]+(?:(?:e|que|dizendo|avisando|falando) )*(?:el[ae] )?)?(?:(?:ja|ai|agora|hoje|so) )*`;
const PRA_QUEM = '(?:para|pra|pro|d[aeo]|n[ao]|a|o|com)';
const CONTA: Record<'faltou' | 'chegou' | 'confirmou', string> = {
  faltou: '(?:faltou|nao (?:veio|apareceu|compareceu)|(?:deu|levou|tomou) (?:um )?(?:bolo|cano|furo))',
  chegou: '(?:chegou|acabou de chegar|apareceu aqui|(?:esta|ta|tah) (?:aqui|(?:n[ao] )?(?:sala de espera|recepcao|balcao|clinica)|esperando)|(?:esta|ta|tah) na (?:sala de espera|recepcao|clinica))',
  confirmou: '(?:confirmou|(?:(?:esta|ta) )?(?:confirmad[ao]|confirmando))',
};
/** O mesmo, dito como ordem ou com o verbo na frente: "marca falta para a Nair", "chegou a Ângela". */
const MANDA: Record<keyof typeof CONTA, string> = {
  faltou: `(?:(?:marc|d|registr|lanc|anot|bot|coloc)(?:a|ar|e|ou|ue)|poe|marque|coloque) (?:a |uma? )?falta ${PRA_QUEM}|falta (?:para|pra|pro|d[ao])|faltou (?:a|o|dona|seu)`,
  chegou: `(?:(?:marc|d|registr|lanc|anot|confirm)(?:a|ar|e)|marque) (?:a |uma? )?chegada ${PRA_QUEM}|chegada d[ao]|chegou (?:a|o|dona|seu)|acabou de chegar (?:a|o|dona|seu)`,
  confirmou: `confirm(?:a|e|ei) (?:(?:a )?(?:presenca|consulta|sessao|visita|o? ?horario) )?(?:d[ao]|com|a|o|dona|seu)|confirmou (?:a|o|dona|seu)`,
};
const conta = (k: keyof typeof CONTA) => (t: string): boolean => new RegExp(`${DELA}${CONTA[k]}\\b`).test(t) || new RegExp(`^(?:${MANDA[k]}) (?:(?:a|o|dona|seu) )?(?!(?:${COISA})\\b)[a-z]{2,}`).test(t);
const CONTAM = new Set<Faz>(['chegou', 'faltou', 'confirmou']);

type Regra = [Faz, (t: string, c: Contexto) => boolean];
const eh = (r: RegExp) => (t: string): boolean => r.test(t);
const DESMARCOU = new RegExp(`${DELA}(?:desmarcou|cancelou)\\b`);
const VALOR = /\b(?:r\$|reais|real|contos?|pila|pix|credito|debito|dinheiro|cartao|boleto)\b|r\$/;
/** Pôr na lista de quem espera vaga. Tirar dela é na própria lista, com a pessoa à vista. */
const ESPERA = /^(?:(?:bot|po|coloc|inclu|adicion|acrescent|entr|deix|guard|marc)[a-z]* .*\b(?:lista|fila) de espera\b|(?:lista|fila) de espera (?:para|pra)\b)/;
/** Ficha nova de quem se trata. Gente da equipe, convênio, serviço e material têm a tela deles. */
const CADASTRA = /^(?:cadastr(?:a|ar|e)|(?:abr(?:e|ir) )?ficha nova (?:para|pra|pro|d[aeo])(?= )|(?:paciente|cliente) nov[oa])\b(?! (?:(?:a|o|um|uma|os|as|nov[oa]s?|outr[oa]s?|mais) )*(?:recepcion|secretari|medic|doutor|dra?\b|enferm|funcion|usuari|colaborad|equipe|profission|convenio|servic|procedim|material|materia|produto|estoque|sala|fornecedor|contas?\b|despesa|boleto|modelo|preco|tabela|feriado|exame|alergia|vacina|receita|remedio|pacote|motivo|empresa|banco|pix\b|horario|tutor|senha))/;
const QUER = '(?:quer(?:ia)?|precis(?:a|ou)(?: de)?|pediu (?:para|pra)|gostaria de|perguntou se (?:da (?:para|pra)|pode))';
/** "Nair quer mudar o exame das 15h para segunda": o recado de quem ligou é pedido para remarcar. */
const QUER_MUDAR = new RegExp(`${DELA}${QUER} (?:mudar|passar|trocar|remarcar|adiar|antecipar|transferir|jogar|reagendar)\\b(?!.*\\b(?:senha|telefone|endereco|convenio|forma|medic[oa]|remedio)\\b)`);
/** "A Teresa vai chegar atrasada": quem atende precisa saber. Quem fala de si tem o próprio pedido. */
const ATRASA = new RegExp(`^(?!(?:(?:a|o) )?(?:estou|to|tou|vou|chego|avis\\w*|fal\\w*|diz\\w*|doutora?|medic[oa]|dra?|enferm\\w+)\\b)${DELA.slice(1)}(?:(?:vai |deve |pode )?(?:se )?(?:chegar |chega )?(?:uns |umas )?(?:\\d+ ?min\\w* |meia hora |uma hora )?(?:atrasar|atrasad[ao]|depois da hora)|(?:esta|ta) (?:pres[ao] no transito|atrasad[ao]))\\b`);
const PUXA = /^(?:bot|po|coloc|pass|jog|pux|mud|troc)[a-z]* .*\bmais (?:cedo|tarde)\b/;
const REGRAS: Regra[] = [
  ['espera', eh(ESPERA)],
  ['cadastra', eh(CADASTRA)],
  ['recado', eh(ATRASA)],
  ['remarcar', eh(QUER_MUDAR)],
  ['remarcar', (t) => PUXA.test(t) && !HORA.test(t)],
  ['faltou', conta('faltou')],
  ['chegou', conta('chegou')],
  ['pix', eh(/^(?:cobr(?:a|ar|e)\b.*\bpix\b|(?:(?:mand|envi|ger|pass|faz)(?:a|ar|e|er)? (?:o |um )?)?(?:(?:qr(?: ?code)?|codigo|cobranca|link|copia e cola)(?: (?:d[eo]|n[oa]|por|via))? )?pix\b(?: d[eo] [\d.,]+(?: reais)?)? (?:para|pra|pro|d[ao] (?:consulta|sessao|visita|atendimento|horario)\b)|(?:qr(?: ?code)?|codigo|cobranca|link|copia e cola) (?:d[eo]|n[oa]|por|via|em) pix\b)/)],
  ['tarefa', eh(/^(?:nao (?:me )?(?:deix\w+ (?:eu )?|posso )?esquec\w+(?: de)?|(?:adiciona\w* |anota\w* |bota )?(?:uma )?tarefa\b(?! (?:de casa|para casa))|me lembr\w+|lembrete\b|anot\w+(?: ai)? ?(?:que\b|para\b|pra\b|:)|anot\w+ (?:ai\b,? ?(?!(?:uma? |a |o )?(?:despesa|gasto|entrada|saida|pagamento)\b)(?=\w)|(?!hemogr)[a-z]{2,}[aei]r\b))/)],
  ['atraso', eh(/^(?:avis\w+ (?:que )?)?(?:eu )?(?:(?:me )?atrasar (?:uns |umas )?(?:\d|meia|uma)|(?:estou|to|tou|vou|vamos|estamos|chego|chegando|me|aqui)\b.{0,30}\batras\w+|atrasad[ao] \d+|atras(?:o|ei) (?:de )?(?:uns )?\d+|\d+ ?min\w* (?:de )?atras\w+|chego (?:em|daqui) \d+ ?min)|^(?:avis\w+ (?:(?:a |o |os |as |para |pra )*(?:recepcao|equipe|todo mundo|todos|pessoal|pacientes) )?)?(?:que )?(?:eu )?(?:vou|estou|to) \d+ ?min\w* atras\w+/)],
  ['tarefa', (t, c) => {
    const m = /^(?:lembr\w+|ped(?:e|ir|e pra|e para)|manda\w*|solicit\w+) (?:para |pra |pro |a |o |ao )?(?:o |a )?(.*)$/.exec(t);
    if (/^lembr\w+ (?:de|que)\b/.test(t)) return true;
    const alvo = m && gente(m[1]!, c);
    return Boolean(alvo && alvo.i === 0 && /^ (?:de|para|pra|ligar|\w+[aei]r)\b/.test(m![1]!.slice(alvo.f)));
  }],
  ['recado', (t, c) => {
    const m = /^(?:(?:manda\w*|escrev\w+|deix\w+|envi\w+|pass\w+) )?(?:um )?(?:recado|aviso|avis[ae]\w*|fal(?:a|ar|e)|di(?:z|ga|zer)|comunic\w+|mensagem|manda\w*) (?:para |pra |pro |a |ao |com |na |no )?(?:o |a |os |as )?(.*)$/.exec(t);
    const alvo = m && gente(m[1]!, c);
    return Boolean(alvo && alvo.i === 0) || /^(?:(?:manda|deixa|escreve)\w* )?(?:um )?recado (?:para|pra|pro|na|no)\b/.test(t);
  }],
  ['mensagem', eh(/^(?!.*\b(?:para|pra|a) (?:quem|todos|todas|todo mundo|(?:os|as) (?:pacientes|clientes))\b)(?:(?:(?:manda\w*|envi\w+|escrev\w+) )(?:uma? )?(?:mensagem|whats\w*|zap|confirmacao|aviso|lembrete)|mensagem (?:para|pra|pro|de)|avis[ae]r? (?:(?:a |o |para |pra )\w+|(?:ela|ele)\b)|lembr[ae]r? (?:a|o) \w+(?: \w+)? (?:da|do|que|de)\b|confirm[ae]r? (?:com )(?:a |o )?\w+)/)],
  ['imprimir', eh(/^(?:imprim\w+|tir[ae]r? uma copia d[ae]|agenda (?:impressa|no papel|em papel)).{0,40}\b(?:agenda|dia|horarios?|semana|pacientes de hoje)\b|^agenda (?:impressa|no papel)|^imprim\w+ (?:hoje|amanha)/)],
  ['bloquear', eh(TUDO)],
  ['bloquear', eh(/^(?:bloque\w+|tranc(?:a|ar|ue)|trav(?:a|ar|e)) .*|^fech(?:a|ar|e|em) (?!.*\b(?:caixa|conta|contas|orcamento|mes|consulta|atendimento|porta|venda|plano)\b)(?!(?:o )?dia\s*$)(?!(?:o )?dia de hoje$)|^(?:nao (?:vou )?(?:atend\w+|marc\w+ (?:ninguem|nada|mais ninguem))|(?:tir\w+ |dia de )?folga\b|sem (?:agenda|atendimento))/)],
  ['desmarcar', eh(/^(?:desmarc(?:a|ar|que)|cancel(?:a|ar|e)|tir(?:a|ar|e) .{2,40}\bda agenda)\b(?!.*\b(?:receita|atestado|documento|nota|cobranca|plano|assinatura|mensagem|(?<!\b(?:a|por) )pedido|recado|tarefa|orcamento|guia|bloqueio)\b)/)],
  ['remarcar', eh(/^(?:remarc(?:a|ar|que)|reagend(?:a|ar|e))\b|^(?:mud(?:a|ar|e)|troc(?:a|ar|que)|pass(?:a|ar|e)|jog(?:a|ar|ue)|adi(?:a|ar|e)|antecip(?:a|ar|e)|empurr(?:a|ar|e)|transfer(?:e|ir)|puxa(?:r)?)\b(?=.*(?:\b(?:para|pra|pras|pro|as|em)\b.*(?:\bamanha|hoje|segunda|terca|quarta|quinta|sexta|sabado|semana|mes|\bdia|\d)|horario|semana|\bdias?\b|\d ?h))(?!.*\b(?:senha|preco|valor|nome|telefone|convenio)\b)/)],
  ['atestado', eh(/^(?:atestado|declaracao de comparecimento|comparecimento|afast(?:a|ar|amento|e)\b|dispensa medica|(?:da|dar|libera\w*) (?:um )?(?:\d+ dias? de )?(?:atestado|afastamento))|^\d+ dias? de (?:atestado|afastamento)/)],
  ['encaminha', (t) => /^encaminh\w+/.test(t) || new RegExp(`^(?:mand(?:a|ar|e)|pass(?:a|ar)|indic(?:a|ar)|refere\\w*) .*\\b(?:para|pra|pro|ao)\\b (?:o |a |um |uma )?(?:${ESPECIAL})\\b`).test(t)],
  ['marcar', (t, c) => /^(?:marc(?:a|ar|e|ando)|marque|agend(?:ar|e|ando)|encaix(?:a|ar|e|o|ar)|retorno\b(?! d[ao] exame)|volt(?:a|ar) (?:em|daqui|dia|n[ao])|horario (?:para|pra|d[ao])|vaga (?:para|pra))\b/.test(t)
    || /^agenda\b(?! (?:d[aeo]s? |cheia|vazia|livre|hoje|amanha|semana)(?!.*\d ?h\b.*))/.test(t) && /^agenda (?:a|o|para|pra|um|uma|consulta|retorno|\w+ .*(?:\d|amanha|hoje|feira|segunda|terca|quarta|quinta|sexta))/.test(t)
    || (/^(?:bot(?:a|ar|e)|po(?:e|r|nha)|coloc(?:a|ar)|coloque|jog(?:a|ar))\b/.test(t) && TEMPO.test(t) && !/\b(?:estoque|recado|tarefa|receita)\b/.test(t))
    || (/^(?:consulta|sessao|avaliacao|procedimento)\b/.test(t) && TEMPO.test(t) && /\b(?:para|pra|pro|com|d[ao])\b/.test(t))
    || (c.tipos.some((x) => x.nome.length > 3 && t.startsWith(`${semAcento(x.nome)} `)) && HORA.test(t))],
  ['baixa', (t) => !/r\$|\breais\b/.test(t) && (/^(?:(?:da|dar|de|dei) )?baixa\w* (?!n[ao] (?:pagamento|parcela|conta|boleto))/.test(t) && !/\b(?:pagamento|parcela|conta|boleto|orcamento)\b/.test(t) || /^(?:usei|usamos|gastei|gastamos|consumi\w*|tirei|abri) (?:\d|uma? |mei[ao] )/.test(t) && !/^gast\w+ \d+(?:,\d+)? (?:em|com|n[ao])\b/.test(t) && !/\b(?:dias?|horas?|minutos?|anos?)\b/.test(t) || /^(?:tir(?:a|ar|e)|saida de|sai) .*\bdo estoque\b/.test(t))],
  ['despesa', (t) => (/^(?:despesa|gasto|pagamento d[aeo] (?:aluguel|luz|agua|internet|telefone|salario|condominio|imposto|fornecedor|contador\w*|funcionari\w+|limpeza|material))\b/.test(t) || (/^compr(?:ei|amos|a (?=d[aeo]))\b/.test(t) && (VALOR.test(t) || /\bpor \d/.test(t))) || (/^(?:pag(?:a|ar|uei|amos)|gast(?:ei|amos)|conta d[aeo]|boleto d[aeo]|saida|lanc\w+ (?:uma |um |a |o )?(?:despesa|gasto|conta|boleto|saida|nota|aluguel|salario)|anot\w+ (?:uma |um )?(?:despesa|gasto)|aluguel|salario)\b/.test(t) && /\d/.test(t.replace(/\bdia \d+|\d+\/\d+/g, ''))))],
  ['receber', (t) => /^(?:receb(?:e|er|i|a|o)|recebimento|cobr(?:a|ar|e|o)|lanc\w+ (?:o |um |a |uma )?(?:pagamento|recebimento|entrada|pix|parcela)|baixa n[ao] (?:pagamento|parcela)|da baixa n[ao] (?:pagamento|parcela)|pix de|pagamento d[aeo])\b/.test(t) ? VALOR.test(t) || /\d/.test(t) || /^cobr|pagamento|parcela|consulta/.test(t) : new RegExp(`${DELA}(?:pagou|acertou|quitou)\\b`).test(t)],
  ['exame', (t) => !/\d ?(?:mg|mcg|ng|ui|g|%)\b/.test(t) && new RegExp(`^(?:(?:ped(?:e|ir|ido|idos)|solicit\\w+|requisi\\w+)(?: (?:de|do|da|um|uma|o|a|os|as))*(?: exames?(?: de)?)? (?:.*\\b)?(?:${EXAMES}|exames?)\\b|exames? de|(?:${EXAMES})\\b)`).test(t) || /^(?:pedido|ped(?:e|ir)|solicit\w+)(?: (?:de|um|uma|os|o))* exames?\b/.test(t)],
  ['receita', (t) => /^(?:receit(?:a|ar|e|inha)|prescrev(?:a|e|er|o)|prescri\w+|renov(?:a|ar|e|o)\b(?!.*\b(?:contrato|plano|assinatura|convenio)\b)|repet(?:e|ir|a) (?:a )?(?:ultima )?(?:receita|prescricao))\b/.test(t) || REMEDIO.test(t) || REMEDIO_CURTO.test(t)],
  ['desmarcar', eh(DE_QUEM_NAO_VEM)],
  ['desmarcar', eh(DESMARCOU)],
  // Depois da mensagem de confirmação: "confirma com a Nair" pergunta a ela, e não conta que ela confirmou.
  ['confirmou', conta('confirmou')],
  ['ficha', eh(/^(?:abr(?:e|ir|a)|ver|mostr\w+|vai (?:na|para a|pra)|ficha|prontuario|historico|cadastro|ir para)\b(?=.*\b(?:ficha|prontuario|historico|cadastro) d[aeo])/)],
];
const TEMPO = /\b(?:hoje|amanha|segunda|terca|quarta|quinta|sexta|sabado|semana|mes que vem|dia \d+|\d+\/\d+|as \d+|\d+ ?h\b|\d+h\d+|\d+:\d\d|em \d+ dias|encaixe)\b/;
const HORA = /\b(?:as \d{1,2}|\d{1,2} ?h\b|\d{1,2}h\d\d|\d{1,2}:\d\d|meio[- ]dia)\b/;
/** Conversa sobre o que já foi não é pedido. */
const JA_FOI = /\b(?:pediu|trouxe|veio|tomou|tomava|fez|fiz|tinha|usava|estava|disse|falou|ontem|anteontem|faltou|recebeu|marcou|remarcou|desmarcou|cancelou|entregou|levou|chegou|semana passada|mes passado|ja (?:tem|toma|fez|foi)|foi (?:marcad|feit|entreg)\w+|esta tomando|ha \d+ (?:dias|meses|anos)|perdeu|rasgou)\b/;
/** "Marca a Nair ontem": é pedido, com o dia errado. Só quando nenhum outro dia foi dito. */
const ONTEM = /\b(?:para |pra )?(?:ante)?ontem\b/;
const soOntem = (faz: Faz, s: string): boolean => faz === 'marcar' && ONTEM.test(s) && !TEMPO_DIA.test(s) && !JA_FOI.test(s.replace(ONTEM, ''));
const TEMPO_DIA = /\b(?:hoje|amanha|segunda|terca|quarta|quinta|sexta|sabado|domingo|semana|mes|dia \d+|\d+\/\d+|em \d+ dias)\b/;
const LIVRE = new Set<Faz>(['recado', 'tarefa', 'mensagem']);
const PERGUNTA = /^(?:quant[oa]s?|quem|qual|quais|quando|que horas|o que|onde|como|por ?que|sera|tem|ha|cabe|proxim[oa]s?|da (?:para|pra))\b/;

/** "Amanhã às 10 marca a Nair": o quando veio na frente. */
const ANTES_DO_VERBO = /^(?:(?:hoje|amanha|depois de amanha|(?:n?a )?(?:segunda|terca|quarta|quinta|sexta|sabado)(?:-feira)?|dia \d{1,2}(?:\/\d+)?|as \d{1,2}(?::\d\d|h\d*)?|\d{1,2}h\d*|de manha|a tarde)[, ]+)+(?=nao (?:vou )?atend|(?:re|des)?marc|agend|encaix|bloque|fech|cancel|bot|poe|coloc)/;
const GERA = /\b(?:gera|gerar|gere|cria|criar|crie|emite|emitir|emita|faz|fazer|faca|prepara|preparar)\b[^,.;]{0,12}\bpix\b/;
function intento(t: string, c: Contexto): Faz | null {
  let u = t.slice(semLead(t));
  u = u.slice(ANTES_DO_VERBO.exec(u)?.[0].length ?? 0);
  if (!u) return null;
  // "Me lembra amanhã às 8 de ligar": o quando no meio não muda o que se pede.
  if (/\bme $/.test(t.slice(0, semLead(t))) && /^lembr(?:a|ar|e)\b/.test(u)) return 'tarefa';
  // "Pix de 200 da Nair" é dinheiro que entrou; "gera o Pix de 200 da Nair" pede o código.
  if (GERA.test(t) && /^pix\b/.test(u)) return 'pix';
  // "Não esquece de ligar" é pedido; "não marca a Nair" é o contrário de um.
  const nega = /^nao\b/.test(u);
  if (/\b(?:nov[oa]|faz(?:er)?|faca) (?:[oa] |uma? )?$/.test(t.slice(0, semLead(t))) && /^(?:(?:paciente|cliente)|(?:cadastro|ficha) (?:para|pra|pro|d[aeo])) [a-z]/.test(u) && CADASTRA.test(`cadastra ${u.replace(/^(?:cadastro|ficha) \w+ /, '')}`)) return 'cadastra';
  for (const [faz, r] of REGRAS) if (r(u, c) && (!nega || faz === 'tarefa' || faz === 'bloquear')) return faz;
  return null;
}

/* ---------- de quem é, para quem vai ---------- */
const CARGOS: [RegExp, Cargo | null, string][] = [
  [/^(?:a )?(?:recepcao|recepcionista|secretaria|balcao)\b/, 'Recepcao', 'Recepção'], [/^(?:o )?financeiro\b/, 'Financeiro', 'Financeiro'],
  [/^(?:a )?enfermagem\b/, 'Enfermagem', 'Enfermagem'], [/^(?:a )?(?:gerencia|gerente|direcao)\b/, 'Gerencia', 'Gerência'],
  [/^(?:toda a |a )?(?:equipe|todo mundo|todos|pessoal|galera|geral|time)\b/, null, 'Toda a equipe'],
];
const TIT = /^(?:dra?|enf|enfermeir[ao]|prof|profa|doutora?)\.? /;
/** Alguém da equipe no começo do texto: nome, cargo ou todo mundo. */
function gente(t: string, c: Contexto, o = t): { v: ParaQuem; i: number; f: number; /** Mais de um com o mesmo nome. */ qual?: boolean } | null {
  for (const [r, cargo, nome] of CARGOS) {
    const m = r.exec(t);
    if (m) return { v: cargo ? { cargo, nome } : { todos: true, nome }, i: 0, f: m[0].length };
  }
  const s = TIT.exec(t)?.[0].length ?? 0;
  const um = /^[a-z]+/.exec(t.slice(s))?.[0];
  const eles = c.equipe.filter((p) => p.id !== c.eu.id && nomes(p.nome)[0] === um);
  if (!um || !eles.length) return null;
  const { f, extra } = sobrenome(t, o, s + um.length, eles);
  const v = extra.length ? eles.filter((p) => extra.every((w) => nomes(p.nome).includes(w))) : eles;
  // "Davi Souza" não é o Davi da equipe: é outra pessoa.
  return v[0] ? { v: { id: v[0].id, nome: v[0].nome }, i: 0, f, ...(v.length > 1 && { qual: true }) } : null;
}
const nomes = (n: string): string[] => plano(n).replace(TIT, '').split(' ');
/** Os mais comuns do país. Escrito em minúscula, é por eles que se sabe que a palavra depois do nome é sobrenome. */
const SOBRENOMES = new Set('silva santos oliveira souza sousa rodrigues ferreira alves pereira lima gomes costa ribeiro martins carvalho almeida lopes soares fernandes vieira barbosa rocha nascimento andrade moreira nunes marques machado mendes freitas cardoso goncalves santana teixeira araujo correia correa castro moura azevedo batista barros monteiro cavalcanti cavalcante melo miranda duarte farias pires rezende resende bezerra siqueira macedo tavares guimaraes coelho borges brito'.split(' '));
/** Até onde vai o sobrenome a partir de `f`: as palavras que são de alguém da lista, as que vêm com maiúscula e as comuns. */
function sobrenome(t: string, o: string, f: number, eles: { nome: string }[]): { f: number; extra: string[] } {
  const extra: string[] = [];
  for (;;) {
    const m = /^ (?:(?:d[aeo]s?|e) )?([a-z]+(?:['’-][a-z]+)*)/.exec(t.slice(f));
    if (!m) break;
    const w = m[1]!, i = f + m[0].length - w.length;
    if (!eles.some((p) => nomes(p.nome).slice(1).includes(w)) && (VAZIAS.has(w) || TITULO.has(w) || DO_TEMPO.test(w) || (!/^\p{Lu}/u.test(o.slice(i)) && !SOBRENOMES.has(w)))) break;
    extra.push(w);
    f += m[0].length;
  }
  return { f, extra };
}
const TITULO = new Set(['seu', 'dona', 'sr', 'sra', 'senhor', 'senhora', 'paciente', 'cliente', 'crianca', 'bebe', 'menino', 'menina', 'cachorro', 'cachorra', 'cao', 'cadela', 'gato', 'gata']);
const LIGA = new Set(['de', 'da', 'do', 'dos', 'das', 'e']);
const PARA = new Set(['para', 'pra', 'pro']);
const DELE = new Set(['da', 'do', 'de', 'dela', 'dele']);

interface Pal { t: string; i: number; f: number; alta: boolean; quebra: boolean }
function palavras(r: Riscada): Pal[] {
  const v: Pal[] = [];
  let fim = 0;
  for (const m of r.resta.matchAll(/[a-z]+(?:['’-][a-z]+)*/g)) {
    v.push({ t: m[0], i: m.index, f: m.index + m[0].length, alta: /\p{Lu}/u.test(r.o[m.index]!), quebra: !v.length || r.resta.slice(fim, m.index) !== ' ' });
    fim = m.index + m[0].length;
  }
  return v;
}
/** O nome de gente que sobrou na frase, do jeito que foi dito. `solto` aceita nome sem "para" nem "da" na frente. */
function nome(r: Riscada, solto = true): Dito<string> | undefined {
  const v = palavras(r);
  let bom: { a: number; b: number; pts: number } | null = null;
  for (let a = 0; a < v.length; a++) {
    if (VAZIAS.has(v[a]!.t) || TITULO.has(v[a]!.t) || v[a]!.t.length < 2) continue;
    let b = a;
    while (b + 1 < v.length && !v[b + 1]!.quebra && b - a < 5) {
      const n = v[b + 1]!;
      const liga = LIGA.has(n.t) && v[b + 2] && !v[b + 2]!.quebra && !VAZIAS.has(v[b + 2]!.t) && v[a]!.alta === v[b + 2]!.alta;
      if (!liga && (VAZIAS.has(n.t) || TITULO.has(n.t) || (v[a]!.alta && !n.alta))) break;
      b++;
    }
    let k = a, titulo = false, prep = '';
    while (k > 0 && !v[k]!.quebra) {
      const w = v[--k]!.t;
      if (TITULO.has(w)) titulo = true;
      else if (w !== 'a' && w !== 'o') {
        prep = w;
        break;
      } else prep ||= w;
    }
    const pts = (PARA.has(prep) ? 4 : DELE.has(prep) ? 3 : prep === 'a' || prep === 'o' || prep === 'ao' || prep === 'com' || prep === 'na' || prep === 'no' ? 2 : solto || titulo ? 1 : -9) + (titulo ? 3 : 0) + (v[a]!.alta && v[a]!.i > 0 ? 3 : 0);
    if (pts > 0 && (!bom || pts > bom.pts)) bom = { a, b, pts };
    a = b;
  }
  if (!bom) return undefined;
  const [i, f] = [v[bom.a]!.i, v[bom.b]!.f];
  const trecho = r.risca(i, f);
  return { v: trecho.replace(/(^|[\s-])\p{Ll}/gu, (x) => x.toUpperCase()).replace(/ (D[aeo]s?|E) /g, (x) => x.toLowerCase()), trecho, ...(bom.pts < 3 && { palpite: true as const }) };
}
const ELA = /\b(?:(?:para|pra|pro|com|a|o) )?(?:(?:ela|ele)\b|ess[ea] (?:paciente|pessoa|menin[oa]|crianca|bichinho|cachorr[oa]|gat[oa])|est[ea] paciente|(?:o|a) paciente (?:daqui|atual|de agora)|paciente (?:atual|de agora)|[oa] paciente(?= (?:quer|precis|vai)))\b|\bdel[ea]\b/;
function dequem(r: Riscada, p: Passo, solto = true): void {
  const e = r.pega(ELA);
  if (e) p.dela = { v: true, trecho: e.trecho };
  else {
    const n = nome(r, solto);
    if (n) p.quem = n;
  }
}

/* ---------- pedaços comuns ---------- */
/** O dia que já passou: "ontem", "na terça", "terça passada", "dia 20". Hoje também vale. */
function diaQueFoi(r: Riscada, hoje: Dia): Pick<Passo, 'dia'> {
  const o = r.pega(/\b(?:de |d[ao] )?(ante)?ontem\b/);
  if (o) return { dia: { v: somaDias(hoje, o.m[1] ? -2 : -1), trecho: o.trecho } };
  const w = r.pega(/\b(?:n[ao] |d[aeo] )?(domingo|segunda|terca|quarta|quinta|sexta|sabado)(?:[- ]feira)?( passad[ao])?\b/);
  if (w) return { dia: { v: somaDias(hoje, -((diaDaSemana(hoje) - SEMANA.findIndex((x) => semAcento(x) === w.m[1]) + 7) % 7 || 7)), trecho: w.trecho } };
  const d = r.pega(/\b(?:n?o |do |em )?(?:dia )(\d{1,2})(?:\/(\d{1,2}))?\b|\b(?:em |de )?(\d{1,2})\/(\d{1,2})\b/);
  if (!d) return {};
  const n = Number(d.m[1] ?? d.m[3]), mes = Number(d.m[2] ?? d.m[4] ?? 0);
  // Volta dia a dia até o que tem este número: no máximo um ano, e o que não existe não vira outro.
  for (let i = 0; i < 366; i++) {
    const v = somaDias(hoje, -i);
    if (Number(v.slice(8)) === n && (!mes || Number(v.slice(5, 7)) === mes)) return { dia: { v, trecho: d.trecho } };
  }
  return {};
}
function dinheiro(r: Riscada, solto: boolean): Dito<Centavos> | undefined {
  const p = r.pega(/(?:\b(?:de |por |no valor de )?)r\$ ?(\d[\d.]*(?:,\d{1,2})?)(?: ?reais)?/) ?? r.pega(/\b(?:de |por |no valor de )?(\d[\d.]*(?:,\d{1,2})?) ?(?:reais|real|contos?|pila|mangos)(?: e (\d{1,2})(?: centavos)?)?\b/)
    ?? (solto ? r.pega(/\b(?:de |por )?(\d[\d.]*(?:,\d{1,2})?)(?![\d/%:]| ?(?:x|vezes|parcelas|dias?|h\b|horas?|caixas?|unidades?|pares))(?<!dia \d{1,2})\b/) : null);
  if (!p) return undefined;
  const v = leReais(p.m[1]!.replace(/\.$/, ''));
  return v ? { v: v + (p.m[2] ? Number(p.m[2].padEnd(2, '0')) : 0), trecho: p.trecho } : undefined;
}
const FORMAS: [Forma, RegExp][] = [
  ['pix', /\b(?:(?:n?o|em|por|via|pelo|de) )?pix\b/], ['credito', /\b(?:(?:n?o|em|de) )?(?:cartao (?:de|no) )?credito\b/], ['debito', /\b(?:(?:n?o|em|de) )?(?:cartao (?:de|no) )?debito\b/],
  ['dinheiro', /\b(?:em |no |de )?(?:dinheiro(?: vivo)?|especie)\b/], ['boleto', /\b(?:(?:n?o|em|por) )?boleto\b/], ['transferencia', /\b(?:por |via )?(?:transferencia|ted)\b/], ['convenio', /\b(?:pelo |no )?convenio\b/],
];
function forma(r: Riscada): Dito<Forma> | undefined {
  for (const [v, re] of FORMAS) {
    const p = r.pega(re);
    if (p) return { v, trecho: p.trecho };
  }
  r.pega(/\b(?:n?o )?cartao\b/);
  return undefined;
}
function profissional(r: Riscada, c: Contexto, p: Pick<Passo, 'prof' | 'qual'>): void {
  const minha = r.acha(/\b(?:n?a )?(?:minha|comigo|meu)\b/);
  for (const um of new Set(c.profissionais.map((x) => nomes(x.nome)[0]!))) {
    const m = r.acha(new RegExp(`\\b(?:com |d|n|para |pra )?(?:a |o )?(?:(?:dra?|enf|doutora?)\\.? )${um}\\b|\\b(?:com|n)(?: ?[ao])? ${um}\\b|\\b(?:agenda|folga|horario|espera) d[ao] (?:dra?\\.? )?${um}\\b`));
    if (!m) continue;
    const eles = c.profissionais.filter((x) => nomes(x.nome)[0] === um);
    const { f, extra } = sobrenome(r.resta, r.o, m.index + m[0].length, eles);
    const v = extra.length ? eles.filter((x) => extra.every((w) => nomes(x.nome).includes(w))) : eles;
    const nome = r.o.slice(m.index + m[0].length - um.length, f);
    const trecho = r.risca(m.index, f);
    if (v.length === 1) p.prof = { v: v[0]!.id, trecho };
    else p.qual = { v: nome, trecho };
    return;
  }
  // "Fecha a agenda da Carla", e não há Carla: não é a agenda de quem fala.
  const d = r.acha(/\b(?:agenda|folga) d[ao] ((?:dra?|enf|doutora?)\.? )?(?=[a-z])/);
  if (d && deOutro(r, d.index, d.index + d[0].length, p)) return;
  if (minha && c.eu.profissional_id) p.prof = { v: c.eu.profissional_id, trecho: r.o.slice(minha.index, minha.index + minha[0].length).trim() };
}
/** Quem acompanha não é quem atende. */
const ACOMPANHA = /^(?:marid\w+|espos\w+|mulher|mae|pai|pais|filh\w+|irma\w*|avos?|ti[ao]s?|prim[ao]s?|net[ao]s?|namorad\w+|acompanhante|cuidador\w*|tutor\w*|alguem|ninguem|carro|guia|laudo|resultados?|desconto|prioridade|anestesia|sedacao|exames?|dentista|clinica|equipe)$/;
function deOutro(r: Riscada, ini: number, i: number, p: Pick<Passo, 'qual'>): boolean {
  const w = /^[a-z]{2,}/.exec(r.resta.slice(i))?.[0];
  if (!w || VAZIAS.has(w) || TITULO.has(w) || DO_TEMPO.test(w) || ACOMPANHA.test(w)) return false;
  const { f } = sobrenome(r.resta, r.o, i + w.length, []);
  p.qual = { v: alta(r.o.slice(i, f)), trecho: r.risca(ini, f) };
  return true;
}
/** "Marca a Nair com a Dra. Carla": com título, ou com outro nome já na frase, é quem atende, mesmo que ninguém daqui se chame assim. */
function comOutro(r: Riscada, p: Passo): void {
  const m = !p.prof && !p.qual && !p.area && r.acha(/\bcom (?:a |o )?((?:dra?|enf|doutora?)\.? )?(?=[a-z])/);
  if (!m) return;
  const q = new Riscada(r.o);
  [...r.resta].forEach((ch, i) => ch === '|' && q.risca(i, i + 1));
  const fim = m.index + m[0].length;
  if (!deOutro(q, m.index, fim, {}) || (!m[1] && !nome(q))) return;
  deOutro(r, m.index, fim, p);
}
/** "Com o cardiologista", "para a dermato": a especialidade, do jeito que foi dita. */
function especie(r: Riscada, p: Pick<Passo, 'area'>): void {
  const e = r.pega(ESPECIE);
  if (!e) return;
  const f = e.i + e.m[0].length;
  p.area = { v: r.o.slice(f - e.m[1]!.length, f), trecho: e.trecho };
}
function tipoDe(r: Riscada, c: Contexto): Dito<Id> | undefined {
  for (const x of [...c.tipos].sort((a, b) => b.nome.length - a.nome.length)) {
    const n = plano(x.nome).replace(/[^a-z0-9 ]/g, '.').trim();
    const p = r.pega(new RegExp(`\\b(?:(?:para |pra |um |uma |de |a |o )*)${n}\\b(?: (?:com|d[aeo])(?= ))?`));
    if (p) return { v: x.id, trecho: r.o.slice(p.i, p.i + p.m[0].length).replace(/^(?:(?:para|pra|um|uma|de|a|o) )+/i, '').replace(/ (?:com|d[aeo])$/i, '').trim() };
  }
  return undefined;
}
/** Serviço que se marca pelo nome, fora da lista de tipos da clínica. Sem isto, "marca banho" procurava uma pessoa chamada Banho. */
const SERVICO = /\b(?:(?:para |pra |um |uma |de |a |o )*)((?:limpeza|banho|tosa|hidratacao|clareamento|profilaxia|extracao|restauracao|obturacao|canal|implante|botox|toxina|preenchimento|bioestimulador|peeling|microagulhamento|depilacao|laser|drenagem|massagem|aplicacao|podologia|acupuntura|pilates|rpg|castracao|vacina(?:cao)?|vermifugo|coleta|curativo|bioimpedancia)(?: de [a-z]+| (?:facial|corporal|capilar|dental|dentaria|higienica|botulinica|labial|linfatica|modeladora|relaxante|a laser))*)\b/;
function servico(r: Riscada, p: Passo, c: Contexto): void {
  const x = r.pega(SERVICO);
  if (!x) return;
  const f = x.i + x.m[0].length, trecho = r.o.slice(f - x.m[1]!.length, f);
  const dito = x.m[1]!.split(' ').filter((w) => w.length > 3);
  const da = c.tipos.filter((t) => plano(t.nome).split(' ').some((w) => w.length > 3 && dito.includes(w)));
  // "Limpeza de pele" onde a clínica diz "Cuidado da pele": é um só, mas a pessoa confere.
  if (da.length === 1) p.tipo = { v: da[0]!.id, trecho, palpite: true };
  else p.sobrou = trecho;
}
/** Limpa as pontas de um texto que a pessoa ditou. */
const poda = (t: string): string => t.replace(/\|+/g, ' ').replace(/\s+/g, ' ').replace(/^[\s,.:;-]+|[\s,.:;-]+$/g, '').replace(/^(?:e|que|de|do|da|para|pra)\s+(?=\S)/i, '').replace(/\s+(?:e|de|do|da|para|pra|com|no|na|em|o|a)$/i, '').replace(/\s+([,.])/g, '$1').trim();
/** O que ficou sem riscar, com a letra e o acento do original. */
const restante = (r: Riscada): string => poda([...r.resta].map((c, i) => (c === '|' ? '|' : r.o[i])).join(''));

/* ---------- receita ---------- */
/** A mesma leitura da consulta: aqui a frase já é um pedido de receita, e o que não virou remédio volta para a tela dizer. */
function remedios(r: Riscada, p: Passo): void {
  const o = [...r.resta].map((c, i) => (c === '|' ? '|' : r.o[i])).join('');
  const l = leFrase(o, 'ordem');
  const itens = l.itens.filter((x) => !VAZIAS.has(plano(x.nome)));
  if (itens.length) p.remedios = itens.map((x) => ({ nome: alta(x.nome), como: x.como, trecho: poda(o.slice(x.de, x.ate)) }));
  const sobra = [itens[0] ? poda(o.slice(0, itens[0].de)) : poda(o), ...l.duvida].filter((x) => x && plano(x).split(/[^a-z0-9]+/).some((w) => w && !VAZIAS.has(w) && w !== 'remedio'));
  for (const x of naoLidos(o, l, 'ordem')) if (!sobra.some((y) => plano(y).includes(plano(x.trecho)) || plano(x.trecho).includes(plano(y)))) sobra.push(x.trecho);
  if (sobra.length) p.sobrou = sobra.join(', ');
}

/* ---------- cada pedido ---------- */
const VERBO = /^[a-z]+\b/;
function monta(faz: Faz, frase: string, c: Contexto): Passo | null {
  const r = new Riscada(frase);
  const p: Passo = { faz, frase: frase.trim().replace(/[,;.]$/, '') };
  const lead = semLead(r.resta);
  if (lead) r.risca(0, lead);
  const verbo = (re: RegExp): void => void r.pega(re);
  const tempo = (): void => void Object.assign(p, quandoDito(r, c.hoje, c.minuto));
  let largou = '';
  switch (faz) {
    case 'receita': {
      const rep = r.pega(/\brepet(?:e|ir|a) (?:a )?(?:ultima )?(?:receita|prescricao)|\ba mesma receita(?: de sempre)?|\bultima receita|\breceita de sempre|\brenov(?:a|ar|e|o) (?:a )?(?:ultima )?(?:receita|prescricao)\b/);
      if (rep) p.repete = { v: true, trecho: rep.trecho };
      verbo(/\b(?:receit(?:a|ar|e|inha)|prescrev(?:a|e|er|o)|prescricao|renov(?:a|ar|e|o)(?: (?:a )?receita)?)\b(?: (?:de|do|da)(?= ))?/);
      dequemReceita(r, p);
      // "Renova a receita de losartana": disse qual, e vai só ela. Nome que não é de remédio conhecido não vira um.
      if (rep && /\bde\b/.test(r.resta) && r.resta.split(/[^a-z0-9]+/).some(conhece)) delete p.repete;
      if (!p.repete) remedios(r, p);
      return p;
    }
    case 'atestado': {
      if (/comparecimento/.test(r.liso)) p.papel = 'comparecimento';
      verbo(/\b(?:atestado(?: de comparecimento)?|declaracao de comparecimento|afast(?:amento|ar|a|e)|comparecimento)\b/);
      // O papel conta os dias de quando é emitido: outro começo, quem atende escreve.
      const desde = r.pega(/\b(?:a partir d[aeo]|desde)(?: (?:hoje|(?:ante)?ontem|amanha|(?:dia )?\d{1,2}(?:\/\d{1,2})?|segunda|terca|quarta|quinta|sexta|sabado|domingo))\b/);
      if (desde && !/hoje/.test(plano(desde.trecho))) p.sobrou = desde.trecho;
      const d = r.pega(/\b(?:de |por |para |pra |com )?(uma?|\d{1,3}) ?(dias?|semanas?|mes(?:es)?)\b(?: de (?:atestado|repouso|afastamento))?/);
      if (d) p.dias = { v: (/^u/.test(d.m[1]!) ? 1 : Number(d.m[1])) * (d.m[2]!.startsWith('d') ? 1 : d.m[2]!.startsWith('s') ? 7 : 30), trecho: d.trecho };
      else {
        const t = quandoDito(r, c.hoje, c.minuto);
        if (t.dia && !p.papel) {
          const n = Math.round((Date.parse(t.dia.v) - Date.parse(c.hoje)) / 86_400_000) + 1;
          if (/ate/.test(plano(t.dia.trecho)) && n > 0) p.dias = { v: n, trecho: t.dia.trecho };
          else if (n === 1) p.dias = { v: 1, trecho: t.dia.trecho };
        }
      }
      const m = r.pega(/\b(?:por (?:causa|motivo) d[aeo]|devido a|por(?! favor| causa| motivo| \d)) ([a-z ,]+?)(?= (?:para|pra) |[,|]|$)/);
      if (m) p.motivo = { v: r.o.slice(m.i + m.m[0].length - m.m[1]!.length, m.i + m.m[0].length).trim(), trecho: m.trecho };
      break;
    }
    case 'exame': {
      verbo(/^[| ]*(?:(?:ped(?:e|ir|idos?)|solicit\w+|requisi\w+)\b)?(?: ?(?:de|do|da|um|uma|o|a|os|as)\b)*(?: ?exames?\b(?: de(?= ))?)?/);
      // O nome vem antes ou depois dos exames, sempre com "para" ou "da". Exame nunca é nome.
      const guarda = [...r.resta.matchAll(new RegExp(`\\b(?:${EXAMES})\\b${QUAL}`, 'g'))].map((m) => [m.index, m.index + m[0].length] as const);
      const q = new Riscada(r.o);
      q.risca(0, Math.max(0, frase.length - r.resta.replace(/^[| ]+/, '').length));
      for (const [a, b] of guarda) q.risca(a, b);
      dequem(q, p, false);
      const ini = guarda[0]?.[0];
      if (guarda.length && ini !== undefined) {
        const e = poda(q.resta.slice(ini).split('').map((ch, i) => (guarda.some(([a, b]) => i + ini >= a && i + ini < b) ? r.o[i + ini] : ch === '|' ? '|' : r.o[i + ini])).join('').replace(/\s(?:para|pra|pro|da|do|de)(?: (?:a|o|seu|dona|paciente))*\s*\|+.*$/i, '')).replace(/\|/g, '');
        if (e) p.exames = { v: e, trecho: e };
      } else {
        const e = restante(q).replace(/\b(?:uns|umas|os|as)?\s*exames?\b/gi, '').replace(/^\s*(?:de )?(?:rotina)$/i, '').trim();
        if (e.length > 2 && !p.quem) p.exames = { v: e, trecho: e };
      }
      return p;
    }
    case 'encaminha': {
      verbo(/\b(?:encaminh\w+|mand(?:a|ar|e)|pass(?:a|ar)|indic(?:a|ar)|refere\w*)\b/);
      const m = r.pega(/\b(?:por (?:causa|motivo) d[aeo]|devido a|para (?:avaliar|investigar|tratar|avaliacao d[aeo])|pra (?:avaliar|investigar|tratar)|com queixa de) (.+)$/);
      especie(r, p);
      if (m) p.motivo = { v: poda(r.o.slice(m.i + m.m[0].length - m.m[1]!.length, m.i + m.m[0].length)), trecho: m.trecho };
      break;
    }
    case 'marcar': {
      const e = r.pega(/\b(?:de |como |num |um )?encaix(?:a|ar|e|o)\b/);
      if (e) p.encaixe = { v: true, trecho: e.trecho };
      verbo(/\b(?:marc(?:a|ar|e|ando)|marque|agend(?:a|ar|e|ando)|bot(?:a|ar|e)|po(?:e|r|nha)|coloc(?:a|ar)|coloque|jog(?:a|ar)|horario|vaga)\b/);
      const volta = /\bretorno\b|^[| ]*volt(?:a|ar)\b/.test(r.resta);
      verbo(/^[| ]*volt(?:a|ar)\b/);
      profissional(r, c, p);
      const t = tipoDe(r, c) ?? (volta ? { v: c.tipos.find((x) => /retorno/i.test(x.nome))?.id ?? '', trecho: r.pega(/\bretorno\b/)?.trecho ?? 'volta' } : undefined);
      if (t?.v) p.tipo = t;
      else {
        verbo(/\bretorno\b/);
        servico(r, p, c);
      }
      // Mesmo com o nome de quem atende: "consulta de gastro com o Davi" diz qual é o serviço.
      especie(r, p);
      // "No mesmo horário da Nair": a Nair não é quem se marca.
      const igual = r.pega(/\b(?:n?[oa] )?mesm[oa] (?:horario|hora|dia)(?: (?:d[aeo]|que)(?: [ao])? [a-z]+)?\b/);
      if (igual) largou = igual.trecho;
      const foi = r.pega(ONTEM);
      tempo();
      if (foi && !p.dia) p.naoServe = { v: `${alta(foi.trecho.replace(/^(?:para|pra) /i, ''))} já passou.`, trecho: foi.trecho };
      comOutro(r, p);
      if (volta && !c.pode('EditarAgenda') && c.pode('EditarProntuario') && p.dia) p.faz = 'volta';
      break;
    }
    case 'remarcar': {
      if (QUER_MUDAR.test(r.resta.replace(/^[| ]+/, ''))) verbo(/\b(?:(?:o|a) )?(?:horario|consulta|sessao|exame|retorno|visita) del[ae]\b/);
      if (QUER_MUDAR.test(r.resta.replace(/^[| ]+/, ''))) verbo(new RegExp(`\\b(?:${AVISOU}[ ,]+(?:(?:e|que) )*(?:el[ae] )?)?${QUER}\\b`));
      verbo(/\b(?:remarc\w+|reagend\w+|mud(?:a|ar|e)|troc(?:a|ar|que)|pass(?:a|ar|e)|jog(?:a|ar|ue)|adi(?:a|ar|e)|antecip(?:a|ar|e)|empurr(?:a|ar|e)|transfer(?:e|ir)|puxar?|bot(?:a|ar|e)|po(?:e|r|nha)|coloc(?:a|ar)|coloque)\b/);
      // "De hoje para sexta": o primeiro é onde está, o segundo é para onde vai.
      const era = r.pega(/(?<!\bdepois )\bd[eao] (?:hoje|amanha|segunda|terca|quarta|quinta|sexta|dia \d+|\d+\/\d+)(?:-feira)?(?: (?:as )?\d{1,2}(?:[:h]\d{0,2})?(?: horas?)?)?(?= (?:para|pra|pro|as|a) )/);
      if (era) {
        const q = quandoDito(new Riscada(era.trecho.replace(/^d[eao] /i, '')), c.hoje, c.minuto);
        if (q.dia) p.era = { v: { dia: q.dia.v, hora: q.hora?.v ?? null }, trecho: era.trecho };
      } else {
        // "O exame das 15h para segunda": disse a hora em que ela está, e não o dia.
        const h = r.pega(/\bd[ao]s? (\d{1,2})(?::(\d\d)|h(\d\d)?)?(?: horas?)?(?= (?:para|pra|pro) )/);
        if (h && Number(h.m[1]) < 24) p.era = { v: { dia: null, hora: Number(h.m[1]) * 60 + Number(h.m[2] ?? h.m[3] ?? 0) }, trecho: h.trecho };
      }
      verbo(/\b(?:(?:o|a|os|as) )?exames?\b(?: d[aeo](?= ))?/);
      const pux = r.pega(/\bmais (cedo|tarde)\b/);
      if (pux) p.puxa = { v: pux.m[1] as 'cedo' | 'tarde', trecho: pux.trecho };
      profissional(r, c, p);
      const igual = r.pega(/\b(?:n?[oa] |pel[oa] |com [oa] )?mesm[oa] (?:horario|hora)\b/);
      if (igual) p.mesma = { v: true, trecho: igual.trecho };
      tempo();
      comOutro(r, p);
      break;
    }
    case 'desmarcar': {
      if (DESMARCOU.test(r.resta.replace(/^[| ]+/, ''))) verbo(new RegExp(`\\b${AVISOU}\\b`));
      if (/\b(?:todo mundo|tudo|tod[oa]s)\b/.test(r.liso)) return null;
      verbo(NAO_VEM);
      verbo(/\b(?:desmarc\w+|cancel\w+|tir(?:a|ar|e))\b/);
      verbo(/\bda agenda\b/);
      // O que vem depois é outro pedido, e o nome dele não é o de quem sai da agenda.
      const outro = r.pega(/\be (?:guard\w+|segur\w+|deix\w+|oferec\w+|cham\w+|liber\w+|d[ae]r?|pass\w+|coloc\w+|lig\w+) .+$/);
      if (outro) largou = outro.trecho.replace(/^e /i, '');
      // "Desmarca o Rui, ele não pode vir": a vírgula também traz o motivo.
      const m = r.pega(/\b(?:porque|por causa d[aeo]|pois) (.+)$/) ?? r.pega(/, ?((?:el[ea]|nao|vai|esta|ta|pediu|precis\w+|viaj\w+) .+)$/)
        ?? r.pega(/\b(?:por (?:motivo|conta|razao) d[aeo]s?|(?:com |por )?(?:o )?motivo:?(?: (?:e|foi))?(?: d[aeo])?|devido a[os]?|em razao d[aeo]s?|que(?= (?:el[ea]|o|a) )) (.+)$/) ?? r.pega(/\b((?:a |por )pedido .+)$/) ?? r.pega(/\b(?:por|pel[ao]s?) (?!favor|hoje|amanha|agora|enquanto|volta|segunda|terca|quarta|quinta|sexta|sabado|(?:a )?(?:manha|tarde|noite)\b)(.+)$/);
      if (m) p.motivo = { v: poda(r.o.slice(m.i + m.m[0].length - m.m[1]!.length)), trecho: m.trecho };
      tempo();
      break;
    }
    case 'bloquear': {
      // Fechar uma sala é na própria agenda: aqui, por engano, fecharia a clínica.
      if (/\bsalas?\b|\bconsultorio \d/.test(r.liso)) return null;
      const t = TUDO.exec(r.resta.replace(/^[| ]+/, ''));
      if (t) p.tudo = { v: true, trecho: r.risca(r.resta.indexOf(t[0]), r.resta.indexOf(t[0]) + t[0].length) };
      profissional(r, c, p);
      verbo(/\b(?:bloque\w+|fech\w+|tranc\w+|trav\w+|nao (?:vou )?(?:atend\w+|marc\w+ (?:mais )?(?:ninguem|nada))|(?:tir\w+ |dia de )?folga|sem (?:agenda|atendimento))\b/);
      tempo();
      if (!p.dia && !p.hora && !p.turno) return null;
      verbo(/\b(?:minha|meu|a|o|toda a|a agenda|agenda|horario|da clinica|a clinica|clinica)\b(?: agenda\b)?/);
      const m = r.pega(/\b(?:porque|para|pra|por causa d[aeo]|motivo|vou (?:para|pra|a[o]?)|que (?:eu )?vou|tenho|que tenho|por) (?!a?s? ?\|)([a-z][a-z ]+)/);
      const tudo = /\b(?:a )?clinica\b|\bconsultorio\b|\btodo mundo\b|\brecesso\b|\bferiado\b/.exec(r.liso);
      if (tudo && !p.prof && !p.qual) p.todos = { v: true, trecho: r.o.slice(tudo.index, tudo.index + tudo[0].length) };
      const texto = m ? poda(r.o.slice(m.i + m.m[0].length - m.m[1]!.length, m.i + m.m[0].length)) : restante(r).replace(/^(?:a |o |minha |meu |agenda|horário|horario|da|de|das|às|as|,|\s)+/i, '');
      if (texto.length > 2 && !/^(?:agenda|horario|horário|clinica|clínica|consultorio|consultório)s?$/i.test(texto)) p.motivo = { v: alta(texto), trecho: texto };
      return p;
    }
    case 'pix': {
      verbo(/\b(?:cobr(?:a|ar|e)\b|(?:qr(?: ?code)?|codigo|cobranca|link|copia e cola)\b)/);
      verbo(/^[| ]*(?:mand|envi|ger|pass|faz)\w*(?: (?:o|um)\b)?/);
      r.pega(/\b(?:(?:d[eo]|n[oa]|por|via|em|com) )?pix\b/);
      const v = dinheiro(r, true);
      if (v) p.valor = v;
      verbo(/\b(?:d|n|pel)?[ao] (?:consulta|sessao|visita|atendimento|horario)\b/);
      break;
    }
    case 'receber': {
      verbo(/\b(?:receb(?:e|er|i|a|o|imento)|cobr(?:a|ar|e|o)|lanc\w+|(?:da )?baixa|pagou|acertou|quitou)\b(?: (?:o |um |uma |a |n[ao] )?(?:pagamento|recebimento|entrada|parcela)\b)?/);
      const f = forma(r);
      if (f) p.forma = f;
      const x = r.pega(/\b(?:em )?(\d{1,2}) ?(?:x|vezes|parcelas)\b/);
      if (x) p.vezes = { v: Number(x.m[1]), trecho: x.trecho };
      const v = dinheiro(r, true);
      if (v) p.valor = v;
      // "Pagou a consulta de terça": diz qual visita se recebe.
      if (/\b(?:pagou|acertou|quitou)\b/.test(r.liso)) {
        const foi = diaQueFoi(r, c.hoje);
        if (foi.dia) p.dia = foi.dia;
        verbo(/\b(?:(?:a|d?[ao]|n[ao]) )?(?:consulta|sessao|visita|atendimento)\b(?: d[aeo](?= \|))?/);
      }
      break;
    }
    case 'despesa': {
      verbo(/\b(?:(?:lanc\w+|anot\w+) (?:uma |um |a |o )?)?(?:despesa|gasto|saida|pagamento)\b(?: (?:de|do|da|com)(?= \|| [a-z]))?|^[| ]*(?:pag(?:a|ar|uei|amos)|gast(?:ei|amos)|compr(?:ei|amos)|lanc\w+)\b/);
      const f = forma(r);
      if (f && !/^boleto$/i.test(f.trecho)) p.forma = f;
      const x = r.pega(/\b(?:em )?(\d{1,2}) ?(?:x|vezes|parcelas)\b/);
      if (x) p.vezes = { v: Number(x.m[1]), trecho: x.trecho };
      const todo = r.pega(/\b(?:(?:n?o )?todo (?:santo )?mes|todos os meses|cada mes|mensal(?:mente)?|por mes|(?:todo|cada) dia (\d{1,2})(?: (?:do|de cada|de todo) mes)?)\b/);
      if (todo) {
        p.mensal = { v: true, trecho: todo.trecho };
        const d = Number(todo.m[1] ?? 0);
        for (let i = 0; d && !p.dia && i < 62; i++) if (Number(somaDias(c.hoje, i).slice(8)) === d) p.dia = { v: somaDias(c.hoje, i), trecho: todo.trecho };
      }
      verbo(/\b(?:que )?venc\w+\b(?= (?:em |n[ao] |dia |hoje|amanha|segunda|terca|quarta|quinta|sexta|sabado|\d))/);
      const vence = quandoDito(r, c.hoje, c.minuto);
      if (vence.dia) p.dia = vence.dia;
      const foi = r.pega(/\b(ante)?ontem\b/);
      if (foi) p.dia = { v: somaDias(c.hoje, foi.m[1] ? -2 : -1), trecho: foi.trecho };
      const v = dinheiro(r, true);
      if (v) p.valor = v;
      const texto = restante(r).replace(/^(?:um|uma|o|a|os|as|de|com|do|da|e|conta d[eao])\s+/i, (s) => (/^conta/i.test(s) ? s : '')).replace(/\s+(?:de|com|por|no|na)$/i, '');
      if (texto.length > 1) p.texto = { v: alta(texto), trecho: texto };
      return p.valor || p.texto ? p : null;
    }
    case 'baixa': {
      verbo(/\b(?:(?:da|dar|de|dei) )?baixa\w*(?: (?:em|n[ao]|de)(?= ))?|^[| ]*(?:usei|usamos|gastei|gastamos|consumi\w*|tirei|abri|tir(?:a|ar|e)|saida(?: de)?|sai)\b/);
      verbo(/\b(?:d|n)?o estoque\b|\bestoque\b/);
      const q = r.pega(/\b(\d{1,4}|uma?|meia duzia de|meia duzia|uma duzia de)\b(?: (?:pares|par|caixas?|unidades?|ampolas?|frascos?|pacotes?|rolos?|seringas(?= de)|tubos?) de\b)?/);
      if (q) p.quantidade = { v: /meia/.test(q.m[1]!) ? 6 : /duzia/.test(q.m[1]!) ? 12 : /^u/.test(q.m[1]!) ? 1 : Number(q.m[1]), trecho: q.trecho };
      const em = r.pega(/\b(?:n[ao]|com a|com o|para a|para o) ([a-z]+(?: [a-z]+)?)$/);
      if (em && /\p{Lu}/u.test(r.o[em.i + em.m[0].length - em.m[1]!.length]!)) p.sobrou = em.trecho;
      const i = restante(r).replace(/^(?:de|do|da|um|uma|o|a)\s+/i, '');
      if (!i) return null;
      p.item = { v: i, trecho: i };
      return p;
    }
    case 'imprimir': {
      verbo(/\b(?:imprim\w+|tir\w+ uma copia)\b/);
      profissional(r, c, p);
      tempo();
      return p;
    }
    case 'atraso': {
      if (!/\d|meia|uma hora/.test(r.resta) && !/atras/.test(r.resta)) return null;
      const m = r.pega(/\b(meia hora|uma hora|\d{1,3}) ?(min\w*|h\w*)?\b/);
      const n = !m ? 0 : m.m[1] === 'meia hora' ? 30 : m.m[1] === 'uma hora' ? 60 : Number(m.m[1]) * (m.m[2]?.startsWith('h') ? 60 : 1);
      if (n && n <= 600) p.minutos = { v: n, trecho: m!.trecho };
      return p;
    }
    case 'tarefa': {
      if (/^(?:lembr(?:a|ar|e|ete)\b|nao (?:me )?(?:deix\w+ (?:eu )?|posso )?esquec)/.test(r.resta.replace(/^[| ]+/, '')) && !/^lembr\w+ (?:a |o )/.test(r.resta.replace(/^[| ]+/, ''))) p.lembra = { v: true, trecho: '' };
      verbo(/^[| ]*(?:nao (?:me )?(?:deix\w+ (?:eu )?|posso )?esquec\w+(?: de)?|(?:adiciona\w* |anota\w* |bota )?(?:uma )?tarefa\b|(?:me )?lembr\w+(?: de| que)?|lembrete\b(?: de| para| pra)?|anot\w+(?: ai)?(?: ?(?:que|para|pra)\b)?|ped(?:e|ir)|manda\w*|solicit\w+)[ :]*/);
      alvo(r, p, c);
      const t = restante(r).replace(/^(?:que|de|para|pra)\s+/i, '');
      if (t) p.texto = { v: alta(t), trecho: t };
      if (/\bel[ae]\b/.test(plano(t))) p.dela = { v: true, trecho: t };
      return p;
    }
    case 'espera': {
      verbo(/^[| ]*(?:bot|po|coloc|inclu|adicion|acrescent|entr|deix|guard|marc)[a-z]*\b/);
      profissional(r, c, p);
      verbo(/\b(?:n?a )?(?:lista|fila)\b(?: de espera\b| de\b)?/);
      verbo(/\b(?:so )?(?:pode|se der|se abrir|se vagar)\b/);
      const t = tipoDe(r, c);
      if (t) p.tipo = t;
      const um = '(?:(?:so |de |a |as |pela |pelas |n[ao]s? |nas |aos? |para |pra |qualquer |depois d[ao]s |ate (?:as )?|a partir d[ao]s )*(?:manhas?|tardes?|noites?|(?:segunda|terca|quarta|quinta|sexta|sabado)s?(?:-feiras?)?|hoje|amanha|semana que vem|dia \\d{1,2}(?:\\/\\d{1,2})?|\\d{1,2}(?:h\\d{0,2}|:\\d\\d)))';
      const q = r.pega(new RegExp(`\\b${um}(?:(?:,? (?:e|ou) |, ?| )${um})*`));
      if (q) p.pode = { v: q.trecho.replace(/^(?:para|pra) /i, ''), trecho: q.trecho };
      comOutro(r, p);
      break;
    }
    case 'cadastra': {
      verbo(/^[| ]*(?:cadastr\w+|(?:faz(?:er)? |abr(?:e|ir) )?(?:o |um )?(?:cadastro|ficha)(?: nov[oa])?)\b(?: (?:para|pra|pro|d[aeo])(?= ))?/);
      verbo(/\b(?:(?:o|a|um|uma) )?(?:(?:nov[oa]|outr[oa]) )?(?:paciente|cliente|pessoa)\b(?: nov[oa]\b)?/);
      const fone = r.pega(/(?:\b(?:com |e )?(?:o )?(?:telefone|tel|fone|celular|cel|whats\w*|zap|numero)\.?(?: (?:e|dele|dela|d[ao]))?:? ?)?(\(?\d{2}\)? ?)?(9?\d{4})[- ]?(\d{4})(?!\d)/);
      if (fone) p.fone = { v: [fone.m[1]?.trim(), `${fone.m[2]}-${fone.m[3]}`].filter(Boolean).join(' '), trecho: fone.trecho };
      break;
    }
    case 'recado':
    case 'mensagem': {
      if (faz === 'recado' && ATRASA.test(r.resta.replace(/^[| ]+/, ''))) {
        p.atrasa = { v: true, trecho: p.frase };
        verbo(new RegExp(`\\b${AVISOU}\\b(?:[ ,]+(?:e|que)\\b)?`));
        const m = r.pega(/\b(?:uns |umas )?(?:(\d{1,3}) ?min\w*|(meia hora)|(uma hora))\b/);
        if (m) p.minutos = { v: m.m[2] ? 30 : m.m[3] ? 60 : Number(m.m[1]), trecho: m.trecho };
        verbo(/\b(?:(?:vai|deve|pode|esta|ta) )?(?:se )?(?:cheg\w+ )?(?:\| ?)?(?:atras\w+|depois da hora|pres[ao] no transito)\b/);
        verbo(/\b(?:vai|deve|pode|esta|ta|cheg\w+)\b/);
        verbo(/\b(?:hoje|agora)\b/);
        break;
      }
      verbo(/^[| ]*(?:(?:manda\w*|escrev\w+|deix\w+|envi\w+|pass\w+) )?(?:uma? )?(?:recado|aviso|avis[ae]\w*|fal(?:a|ar|e)|di(?:z|ga|zer)|comunic\w+|mensagem|whats\w*|zap|manda\w*|confirmacao|lembrete|lembr[ae]r?|confirm[ae]r?)\b(?: de (?:confirmacao|aviso|retorno))?(?: com(?= (?:a |o )?[a-z]))?/);
      if (faz === 'recado') {
        alvo(r, p, c);
        // "Recado para a Nair": ela não é da equipe. O recado é sobre ela, e a pessoa escreve o resto.
        if (!p.para && !p.qual) {
          const q = new Riscada(frase.split(':')[0]!);
          q.risca(0, Math.min(q.o.length, frase.length - r.resta.replace(/^[| ]+/, '').length));
          const n = nome(q);
          if (n) p.quem = n;
          r.risca(0, q.o.length);
        }
      }
      else {
        // O nome vem logo depois; dali em diante é o recado.
        const corte = /\b(?:que|dizendo|falando|avisando|d[ao] (?:consulta|retorno|sessao|horario)|para (?=[a-z]+[aei]r\b))\b|:/.exec(r.resta);
        const q = new Riscada(corte ? frase.slice(0, corte.index) : frase);
        q.risca(0, frase.length - r.resta.replace(/^[| ]+/, '').length);
        dequem(q, p);
        if (corte) r.risca(0, corte.index);
        else r.risca(0, frase.length);
      }
      const t = restante(r).replace(/^(?:que|dizendo que|dizendo|falando que|avisando que|:)\s*/i, '').trim();
      if (faz === 'mensagem' && /confirm|lembr/.test(r.liso)) p.motivo = { v: 'confirmacao', trecho: p.frase };
      else if (t) p.texto = { v: alta(t), trecho: t };
      if (faz === 'recado' && /\bel[ae]\b/.test(plano(t))) p.dela = { v: true, trecho: t };
      return p;
    }
    case 'ficha':
      verbo(VERBO);
      break;
    case 'volta':
      break;
    case 'chegou':
    case 'faltou':
    case 'confirmou': {
      verbo(new RegExp(`\\b${AVISOU}\\b(?=.*\\b${CONTA[faz]}\\b)`));
      verbo(new RegExp(`\\b${CONTA[faz]}\\b`));
      verbo(new RegExp(`^[| ]*(?:${MANDA[faz]})(?= )`));
      // A falta é de um dia que já foi, e a confirmação, de um que ainda vem. A chegada é agora.
      if (faz === 'faltou') Object.assign(p, diaQueFoi(r, c.hoje));
      tempo();
      if (faz === 'chegou' && p.dia && p.dia.v !== c.hoje) return null;
      profissional(r, c, p);
      verbo(/\b(?:(?:a|d?[ao]|n[ao]) )?(?:presenca|consulta|sessao|visita|atendimento|horario)\b/);
      break;
    }
  }
  // "Marca a mãe da Helena Prado": quem vem é a mãe, e não a Helena.
  const dos = (faz === 'marcar' || faz === 'espera' || faz === 'cadastra') && r.pega(/(?<!\bcom )\b(?:a |o )?(mae|pai|filh[ao]|irma|irmao|espos[ao]|marido|mulher|avo|ti[ao]|net[ao]) d[ao] ((?:seu |dona )?[a-z]+(?: (?:d[aeo]s? )?[a-z]+){0,3})(?= *(?:$|[|,]))/);
  if (dos) {
    const f = dos.i + dos.m[0].length, dele = r.o.slice(f - dos.m[2]!.length, f);
    p.quem = { v: `${alta(r.o.slice(f - dos.m[2]!.length - 4 - dos.m[1]!.length, f - dos.m[2]!.length - 4))} de ${dele.replace(/(^| )\p{Ll}(?=\p{L}{3})/gu, (x) => x.toUpperCase())}`, trecho: dos.trecho };
  } else dequem(r, p, faz !== 'encaminha' || !p.area);
  const outra = r.pega(/^[| ]*e (?:para|pra|pro) (?:(?:a|o|dona|seu) )*([a-z]+(?: [a-z]+){0,3})$|\be (?:para|pra|pro) (?:(?:a|o|dona|seu) )*([a-z]+(?: [a-z]+){0,3})$/);
  if (outra && p.quem) p.mais = outra.trecho.replace(/^e (?:para|pra|pro) (?:(?:a|o|dona|seu) )*/i, '');
  const s = [...r.resta.matchAll(/[a-z]{3,}|\d+/g)].filter((x) => pesa(x[0]) && !TITULO.has(x[0]));
  if (s.length) p.sobrou = [p.sobrou, poda(r.o.slice(s[0]!.index, s.at(-1)!.index + s.at(-1)![0].length + (/^[^|]*/.exec(r.resta.slice(s.at(-1)!.index + s.at(-1)![0].length))?.[0].length ?? 0)))].filter(Boolean).join(', ');
  // Ao desmarcar, o que sobra é o porquê: "o carro quebrou", "desistiu".
  if (faz === 'desmarcar' && p.sobrou && !p.motivo && p.quem) {
    p.motivo = { v: alta(p.sobrou), trecho: p.sobrou };
    delete p.sobrou;
  }
  if (largou) p.sobrou = [p.sobrou, largou].filter(Boolean).join(', ');
  return p;
}
/** Na receita, "para dor" e "de 8 em 8" não são gente: só vale o nome depois de "para" ou "da", no começo ou no fim. */
function dequemReceita(r: Riscada, p: Passo): void {
  const e = r.pega(ELA);
  if (e) return void (p.dela = { v: true, trecho: e.trecho });
  const v = [...r.resta.matchAll(/(?:^|[ ,|])((?:para|pra|pro)(?: (?:a|o))?|d[ao]) ((?:(?:seu|dona|sr|sra|senhora?|paciente|crianca|bebe) )?)([a-z]+(?:[ -][a-z]+){0,4})(?= *(?:$|[,;.:|]| (?:\d|de \d|por \d|uma? |mei[ao] )))/g)];
  for (const m of v.reverse()) {
    const i = m.index + m[0].length - m[3]!.length;
    // "Para a nair azitromicina 500": a palavra colada no número é o remédio, não o sobrenome.
    const colado = /^ \d/.test(r.resta.slice(i + m[3]!.length)) ? /[ ](?:vitamina |acido )?[a-z-]+$/.exec(m[3]!)?.[0].length ?? 0 : 0;
    const f = i + m[3]!.length - colado;
    const q = new Riscada(r.o);
    q.risca(0, i);
    q.risca(f, r.o.length);
    const n = nome(q);
    if (!n || (/^d/.test(m[1]!) && !/\p{Lu}/u.test(r.o[i]!) && m.index + m[0].length < r.resta.trimEnd().length - 1)) continue;
    r.risca(m.index, i + q.liso.slice(i).indexOf(plano(n.trecho)) + n.trecho.length);
    p.quem = { v: n.v, trecho: n.trecho };
    return;
  }
  // Escrito com pressa: "... por 10 dias maria eduarda". Fica como palpite.
  const fim = /\b(?:dias?|semanas?|mes(?:es)?|horas|continuo|dor|febre|noite|jejum) ((?:[a-z]{3,} ?){1,4})$/.exec(r.resta);
  if (fim && !fim[1]!.split(' ').some((w) => VAZIAS.has(w) || /^(?:comer|agua|refeic\w*|copo|deitar|acordar|cada|narina|olho|pele|piorar|passar|melhorar)$/.test(w))) {
    const i = fim.index + fim[0].length - fim[1]!.length;
    const t = r.risca(i, r.o.length);
    p.quem = { v: t.replace(/(^| )\p{Ll}/gu, (x) => x.toUpperCase()), trecho: t, palpite: true };
  }
}
function alvo(r: Riscada, p: Passo, c: Contexto): void {
  const m = /^[| ]*(?:(?:para|pra|pro|a|ao|com|na|no)\b ?)?(?:(?:o|a|os|as)\b ?)?/.exec(r.resta)!;
  const g = gente(r.resta.slice(m[0].length), c, r.o.slice(m[0].length));
  if (!g) {
    // "Pede para o Davi Luz ligar": a tarefa é de alguém, e esse alguém não é da equipe.
    const i = m[0].length + (TIT.exec(r.resta.slice(m[0].length))?.[0].length ?? 0), um = /^[a-z]+/.exec(r.resta.slice(i))?.[0];
    if (p.faz !== 'tarefa' || !um || !gente(um, c)) return;
    const { f } = sobrenome(r.resta, r.o, i + um.length, []);
    p.qual = { v: r.o.slice(i, f), trecho: r.o.slice(i, f) };
    return void r.risca(0, f);
  }
  const dito = { v: g.v, trecho: r.o.slice(m[0].length, m[0].length + g.f) };
  if (g.qual) p.qual = { v: dito.trecho, trecho: dito.trecho };
  else p.para = dito;
  r.risca(0, m[0].length + g.f);
}

/* ---------- quem pode ---------- */
const PRECISA: Record<Faz, (c: Contexto) => boolean> = {
  receita: (c) => c.receita && c.pode('Prescrever') && Boolean(c.eu.profissional_id),
  atestado: (c) => c.atesta !== false && c.pode('EditarProntuario') && Boolean(c.eu.profissional_id),
  exame: (c) => c.exame && c.pode('EditarProntuario') && Boolean(c.eu.profissional_id),
  encaminha: (c) => c.pode('EditarProntuario') && Boolean(c.eu.profissional_id),
  marcar: (c) => c.pode('EditarAgenda'), remarcar: (c) => c.pode('EditarAgenda'), desmarcar: (c) => c.pode('EditarAgenda'), bloquear: (c) => c.pode('EditarAgenda'),
  volta: (c) => c.pode('EditarProntuario'),
  receber: (c) => c.pode('ReceberNoBalcao') || c.pode('EditarFinanceiro'),
  pix: (c) => PRECISA.receber(c) && c.tem('pix'),
  despesa: (c) => c.pode('EditarFinanceiro'),
  recado: (c) => c.tem('recados') && !c.sozinho, tarefa: (c) => c.tem('recados'), atraso: (c) => c.pode('VerAgenda') && c.tem('recados') && !c.sozinho,
  chegou: (c) => c.pode('EditarAgenda') || c.pode('MovimentarFila'), faltou: (c) => PRECISA.chegou(c), confirmou: (c) => PRECISA.chegou(c),
  baixa: (c) => c.tem('estoque'), mensagem: (c) => c.pode('GerenciarCampanhas'),
  espera: (c) => c.pode('EditarAgenda'), cadastra: (c) => c.pode('EditarPaciente'),
  ficha: (c) => c.pode('VerFichaPaciente'), imprimir: (c) => c.pode('VerAgenda'),
};
export const podePedir = (f: Faz, c: Contexto): boolean => PRECISA[f](c);
/** O mesmo, com o pedido na mão. A declaração de comparecimento é da clínica: toda profissão faz, e a recepção também. */
export const alcanca = (p: Passo, c: Contexto): boolean => (p.papel ? c.pode('VerDocumentos') : PRECISA[p.faz](c));
/** A frase é um pedido que se conhece, mas não é desta pessoa: melhor dizer isso do que "não entendi". */
export function foraDaqui(frase: string, c: Contexto): Faz | null {
  const p = entende(frase, { ...c, pode: () => true, tem: () => true, sozinho: false, receita: true, exame: true, atesta: 'dias', eu: { ...c.eu, profissional_id: c.eu.profissional_id ?? 'x' } }).passos.find((x) => !alcanca(x, c));
  return p?.faz ?? null;
}
/** O que a recepção faz por quem atende: em vez de um "não", o pedido vira tarefa para ela. */
const DA_RECEPCAO = new Set<Faz>(['marcar', 'remarcar', 'desmarcar', 'bloquear', 'mensagem', 'volta', 'espera']);
function cabe(p: Passo, c: Contexto): Passo | null {
  if (alcanca(p, c)) return p;
  if (!DA_RECEPCAO.has(p.faz) || c.sozinho || !c.tem('recados')) return null;
  const dito = p.frase.slice(semLead(plano(p.frase)));
  // "Amanhã" lido amanhã é outro dia: o pedido chega com a data.
  const d = p.dia?.v;
  const t = d && !dito.includes(diaCurto(d)) ? `${dito.replace(/[.!]+$/, '')} (${SEMANA[diaDaSemana(d)]}, ${diaCurto(d)})` : dito;
  return { faz: 'tarefa', vira: p.faz, frase: p.frase, para: { v: { cargo: 'Recepcao', nome: 'Recepção' }, trecho: '' }, texto: { v: alta(t), trecho: dito }, ...(p.quem && { quem: p.quem }), ...(p.dela && { dela: p.dela }) };
}
/** Pedidos que falam de uma pessoa: sem nome, herdam o do vizinho. */
export const DE_PESSOA = new Set<Faz>(['receita', 'atestado', 'exame', 'encaminha', 'marcar', 'remarcar', 'desmarcar', 'volta', 'receber', 'pix', 'mensagem', 'ficha', 'chegou', 'faltou', 'confirmou', 'espera', 'cadastra']);

export interface Pedido { /** A frase como foi lida, com números e dedo trocado já arrumados. */ lida: string; passos: Passo[] }
const POR_EXTENSO = '(?:um|uma|dois|duas|tres|quatro|cinco|seis|sete|oito|nove|dez|onze|doze|treze|quatorze|catorze|quinze|dezesseis|dezessete|dezoito|dezenove|vinte|trinta|quarenta|cinquenta|sessenta|setenta|oitenta|noventa|cem|cento|duzent[oa]s|trezent[oa]s|quatrocent[oa]s|quinhent[oa]s|seiscent[oa]s|setecent[oa]s|oitocent[oa]s|novecent[oa]s|mil)';
/** O nome e o recado saem como a pessoa escreveu: "três pinças" não vira "3 pinças", e "Três Irmãos" é o fornecedor. */
function comoDito(frase: string, v: string): string {
  if (!/\d/.test(v)) return v;
  const w = v.split(/\s+/).map((x) => (/^\d+$/.test(x) ? `(?:${x}|${POR_EXTENSO}(?: (?:e )?${POR_EXTENSO})*)` : plano(x).replace(/[.*+?^${}()|[\]\\]/g, '\\$&')));
  const m = new RegExp(`(?<![a-z0-9])${w.join(' +')}(?![a-z0-9])`).exec(plano(frase));
  return m ? alta(frase.normalize('NFC').slice(m.index, m.index + m[0].length)) : v;
}
export function entende(frase: string, c: Contexto): Pedido {
  const x = doJeito(frase, c);
  for (const p of x.passos) if (p.texto && (p.faz === 'despesa' || p.faz === 'recado' || p.faz === 'mensagem')) p.texto = { ...p.texto, v: comoDito(frase, p.texto.v) };
  return x;
}
/** O recado e a mensagem ficam como foram ditos. Na tarefa, só o prazo se corrige. */
function corrigida(dita: string, c: Contexto): ReturnType<typeof emenda> {
  const f = intento(plano(dita), c);
  if (f === 'recado' || f === 'mensagem') return { t: dita };
  return emenda(dita, c.hoje, c.minuto, { so: f === 'tarefa', quem: (x) => (f && monta(f, x, c)?.quem?.trecho) || undefined });
}
function doJeito(frase: string, c: Contexto): Pedido {
  const dita = arruma(frase), { t: lida, confere, solta } = corrigida(dita, c);
  const t = plano(lida);
  const nada: Pedido = { lida, passos: [] };
  if (!/ /.test(t) || (PERGUNTA.test(t) && !/^tem que\b/.test(t))) return nada;
  if (/\?\s*$/.test(t) && !/^(?:voce )?(?:pode|poderia|consegue)\b/.test(t)) return nada;
  const l = /[?!.]+\s*$/.test(lida) ? lida.replace(/[?!.]+\s*$/, '') : lida;
  const u = plano(l);

  const cortes: { ini: number; faz: Faz | null }[] = [{ ini: 0, faz: intento(u, c) }];
  for (const m of u.matchAll(/(?:[,;:]|\.(?= ))\s*(?:(?:e|mais|depois|tambem|ai) )*|\s(?:(?:e|mais|depois|tambem|ai) )+/g)) {
    const at = cortes.at(-1)!;
    const f = m.index + m[0].length;
    // O ponto do "Dr." não acaba a frase.
    if (m[0].startsWith('.') && /\b(?:dra?|sra?|enf|profa?)$/.test(u.slice(0, m.index))) continue;
    if (f >= u.length || f <= at.ini || at.ini + semLead(u.slice(at.ini)) >= f) continue;
    const resto = u.slice(f);
    const faz = intento(resto, c);
    // "Põe o Rui terça 10h30, retorno": o tipo no fim é do mesmo horário, e não outro pedido.
    if (at.faz === 'marcar' && faz === 'marcar' && SO_TIPO.test(resto)) continue;
    // "A Teresa ligou e ela não vem mais": ela é a Teresa.
    if (at.faz === 'desmarcar' && faz === 'desmarcar' && /^el[ae] /.test(resto)) continue;
    if (at.faz === 'remarcar' && faz === 'remarcar' && new RegExp(`^(?:(?:que|el[ae]) )*${QUER}\\b`).test(resto)) continue;
    if (at.faz && LIVRE.has(at.faz) && !/^;|^\. |depois|tambem/.test(m[0])) continue;
    if (faz && !(faz === at.faz && (faz === 'exame' || faz === 'receita' || faz === 'atraso')) && !(at.faz === 'receita' && faz === 'baixa')) cortes.push({ ini: f, faz });
    // "Marca a Nair às 10 e a Rosa às 11": o verbo valeu para as duas.
    else if (!faz && at.faz === 'marcar' && HORA.test(u.slice(at.ini, m.index)) && HORA.test(resto) && /^(?:(?:para|pra|a|o|dona|seu) )*[a-z]{3,}/.test(resto) && !/^(?:as|com|para as|de|n[ao]) /.test(resto)) cortes.push({ ini: f, faz: 'marcar' });
  }
  const passos: Passo[] = [];
  /** O pedaço que não virou pedido nenhum: fica com o pedido ao lado, para a tela dizer que não usou. */
  const largados: { n: number; t: string }[] = [];
  const larga = (t: string): void => void (plano(t).split(/[^a-z0-9]+/).some((w) => pesa(w) && w.length > 1) && largados.push({ n: passos.length, t }));
  let solto: Pick<Passo, 'quem' | 'dela'> | null = null;
  cortes.forEach(({ ini, faz }, i) => {
    const fim = cortes[i + 1]?.ini ?? l.length;
    const pedaco = l.slice(ini, fim).replace(/[\s,;:.]*(?:\s(?:e|mais|depois|tamb[eé]m|a[ií]))*[\s,;:.]*$/i, '');
    const s = plano(pedaco);
    if (!faz) {
      const x = doMeio(pedaco, c);
      if (x) return void passos.push(x);
      // Só um nome antes do pedido: "para a Nair, atestado de 2 dias".
      if (i === 0 && cortes.length > 1 && !JA_FOI.test(s) && s.split(' ').length <= 5) {
        const r = new Riscada(pedaco);
        const q: Passo = { faz: 'ficha', frase: '' };
        dequem(r, q);
        if (q.quem || q.dela) return void (solto = { ...(q.quem && { quem: q.quem }), ...(q.dela && { dela: q.dela }) });
      }
      return larga(pedaco);
    }
    // O motivo de sair da agenda já aconteceu: "desmarca a Nair, ela pediu".
    if (JA_FOI.test(faz === 'atestado' ? s.replace(/\b(?:a partir de|desde) (?:ante)?ontem\b/, '') : faz === 'desmarcar' && DE_QUEM_NAO_VEM.test(s.slice(semLead(s))) ? '' : faz === 'desmarcar' ? s.split(/, | (?:porque|pois) /)[0]! : s) && !['recado', 'tarefa', 'mensagem', 'despesa', 'ficha', 'atraso'].includes(faz) && !CONTAM.has(faz) && !(faz === 'receber' && /\b(?:pagou|acertou|quitou)\b/.test(s)) && !(faz === 'desmarcar' && DESMARCOU.test(s.slice(semLead(s)))) && !soOntem(faz, s)) return larga(pedaco);
    const p = monta(faz, pedaco, c);
    if (!p) return larga(pedaco);
    const { mais, ...um } = semPar(confessa(p, pedaco));
    passos.push(um);
    if (mais) passos.push({ ...um, quem: { v: mais, trecho: mais } });
  });
  // Quem se corrigiu e dava para ler dos dois jeitos confere antes; o que não se sabe no que mexe volta para a tela dizer.
  for (const p of passos) {
    if (confere) for (const k of ['dia', 'hora'] as const) if (p[k]) p[k] = { ...p[k], palpite: true } as never;
    if (solta && !LIVRE.has(p.faz) && !(p.sobrou ?? '').includes(solta)) p.sobrou = [p.sobrou, solta].filter(Boolean).join(', ');
  }
  for (const { n, t: dito } of largados) {
    const p = passos[n - 1] ?? passos[n];
    if (p) p.sobrou = [p.sobrou, dito].filter(Boolean).join(', ');
  }
  // Quem foi dito uma vez vale para a frase toda: primeiro o que veio antes, depois o que vem.
  const falam = passos.filter((p) => DE_PESSOA.has(p.faz));
  let antes = solto as Pick<Passo, 'quem' | 'dela'> | null;
  for (const v of [falam, [...falam].reverse()]) {
    for (const p of v) {
      if (p.quem || p.dela) antes = { ...(p.quem && { quem: p.quem }), ...(p.dela && { dela: p.dela }) };
      else if (antes) Object.assign(p, antes);
    }
    antes = null;
  }
  // "Avisa a Bia que ela vai sair": ela é quem a frase vinha dizendo.
  passos.forEach((p, i) => {
    if (LIVRE.has(p.faz) && p.dela && !p.quem) {
      const q = passos.slice(0, i).reverse().find((x) => x.quem)?.quem;
      if (q) p.quem = q;
    }
    // "Desmarca a Joana e avisa ela": o aviso é do que acabou de mudar.
    const a = p.faz === 'mensagem' && !p.texto && !p.motivo && p.dela && passos[i - 1];
    if (a && a.faz === 'desmarcar') p.texto = { v: 'Seu horário foi desmarcado. Se quiser outro, responda aqui.', trecho: '', palpite: true };
    if (a && p.quem) delete p.dela;
  });
  const marcados = passos.filter((p) => p.faz === 'marcar');
  marcados.forEach((p, i) => {
    const m = marcados[i - 1]?.dia ?? marcados[i + 1]?.dia;
    if (m && !p.dia && p.hora) p.dia = m;
  });
  // "Cadastra o Evaldo e marca amanhã": o cartão do horário já cria a ficha de quem não tem. O telefone fica à vista.
  const ficha = passos.findIndex((p, i) => p.faz === 'cadastra' && (passos[i + 1]?.faz === 'marcar' || passos[i + 1]?.faz === 'espera') && passos[i + 1]!.quem?.v === p.quem?.v && p.quem);
  if (ficha >= 0) {
    const [f] = passos.splice(ficha, 1);
    if (f!.fone) passos[ficha]!.fone = f!.fone;
    if (f!.sobrou) passos[ficha]!.sobrou = [f!.sobrou, passos[ficha]!.sobrou].filter(Boolean).join(', ');
  }
  // O que a pessoa não pode pedir também se diz, quando o resto da frase anda.
  const podem = passos.map((p) => cabe(p, c)), ficam = podem.filter((p) => p !== null);
  passos.forEach((p, i) => {
    const ao = podem[i] ? null : (podem.slice(0, i).findLast((x) => x) ?? podem.slice(i).find((x) => x));
    if (ao) ao.sobrou = [ao.sobrou, p.frase].filter(Boolean).join(', ');
  });
  return { lida, passos: ficam };
}
/** Os verbos e o assunto do próprio pedido: estão na tela pelo nome do cartão. */
const DO_ATO = /^(?:bloque|fech|tranc|trav|folga|atend|marc|desmarc|cancel|limp|imprim|tir|copia|avis|atras|cheg|estou|estamos|vamos|min|hora|recep|equipe|pessoal|pacient|tod[oa]s|ped|solicit|requis|baix|dei|dar|use|usa|gast|consum|abr|sai|mand|envi|escrev|confirm|lembr|mensag|toda|inteir|nada|ninguem|novo|sem$|nao$|porque$|pois$|horarios|coloc|bot|faz|faca|caix|unidade|pares|par$|meia|duzia)/;
/** Pedido que não passa pela sobra comum: o que não está em campo nenhum do cartão volta em `sobrou`. */
const CONFESSA = new Set<Faz>(['exame', 'bloquear', 'imprimir', 'atraso', 'baixa', 'mensagem']);
function confessa(p: Passo, pedaco: string): Passo {
  if (!CONFESSA.has(p.faz)) return p;
  const usadas = new Set<string>();
  for (const x of Object.values(p) as unknown[]) {
    const d = x as Partial<Dito<unknown>> | string;
    if (typeof d === 'string') continue;
    for (const t of [d?.trecho, typeof d?.v === 'string' ? d.v : '', (d?.v as { nome?: string } | undefined)?.nome]) plano(t ?? '').split(/[^a-z0-9]+/).forEach((w) => usadas.add(w));
  }
  plano(p.sobrou ?? '').split(/[^a-z0-9]+/).forEach((w) => usadas.add(w));
  const s = plano(pedaco), i0 = semLead(s);
  const soltas = [...s.matchAll(/[a-z0-9]+/g)].filter((m) => m.index >= i0 && /^\d|[a-z]{3}/.test(m[0]) && pesa(m[0]) && !TITULO.has(m[0]) && !usadas.has(m[0]) && !DO_ATO.test(m[0]) && !(p.faz === 'exame' && /^exames?$/.test(m[0])));
  if (!soltas.length) return p;
  // Vizinhas saem juntas, com as palavrinhas do meio: "por causa do trânsito" diz mais que "trânsito".
  const l: [number, number][] = [];
  for (const m of soltas) {
    const u = l.at(-1);
    if (u && s.slice(u[1], m.index).split(/[^a-z0-9]+/).every((w) => !w || (VAZIAS.has(w) && !usadas.has(w)) || w.length < 3)) u[1] = m.index + m[0].length;
    else l.push([m.index, m.index + m[0].length]);
  }
  return { ...p, sobrou: [p.sobrou, ...l.map(([a, b]) => poda(pedaco.slice(a, b)))].filter(Boolean).join(', ') };
}
/** "Marca Nair e Caio": são duas pessoas. "Souza e Silva" é um sobrenome só. Dinheiro não se repete: o segundo nome volta para a tela dizer. */
function semPar(p: Passo): Passo {
  const m = p.quem && !p.mais && DE_PESSOA.has(p.faz) && /^(.+?) e (\S+)(.*)$/.exec(p.quem.v);
  if (!m || SOBRENOMES.has(plano(m[2]!)) || (m[1]!.split(' ').length > 1 && m[3])) return p;
  // "Para a Nair e pinta a parede": o que tem artigo depois não é nome.
  const so = !new RegExp(`\\be ${plano(m[2]!)} (?:a|o|as|os|uma?)\\b`).test(plano(p.frase));
  const i = plano(p.quem!.trecho).indexOf(' e '), outro = `${m[2]}${m[3]}`;
  const q = { ...p, quem: { ...p.quem!, v: m[1]!, trecho: i > 0 ? p.quem!.trecho.slice(0, i) : p.quem!.trecho } };
  if (!so) {
    const resto = p.frase.slice(plano(p.frase).indexOf(` e ${plano(m[2]!)} `) + 3);
    return { ...q, sobrou: p.sobrou && !resto.includes(p.sobrou) ? `${p.sobrou}, ${resto}` : resto };
  }
  return p.faz === 'receber' || p.faz === 'pix' ? { ...q, sobrou: [p.sobrou, `e ${outro}`].filter(Boolean).join(', ') } : { ...q, mais: outro };
}
const SO_TIPO = /^(?:(?:e|um|uma|para|pra|de) )*(?:consulta|retorno|avaliacao|reavaliacao|exame|procedimento|sessao|encaixe)(?: de [a-z]+)?[\s.!]*$/;
/** "Nair, atestado de 2 dias", "a Nair precisa de um atestado", "Rosa sexta às 10": o pedido vem depois do nome. */
function doMeio(pedaco: string, c: Contexto): Passo | null {
  const s = plano(pedaco);
  if (JA_FOI.test(s) || /\bnao\b/.test(s)) return null;
  // "Nair amanhã às 10": nome, dia e hora, e nada mais, só pode ser horário marcado.
  if (c.pode('EditarAgenda') && HORA.test(s) && !/\d{4}/.test(s)) {
    const p = monta('marcar', pedaco, c);
    if (p?.quem && p.dia && p.hora && !p.sobrou) return { ...p, quem: { ...p.quem, palpite: true } };
  }
  const m = /^((?:(?:para|pra|pro|a|o|dona|seu) )*(?:[a-z]+ ){1,3}?)(?:(?:vai |ta )?(?:quer(?:endo|er)?|precis(?:a|ar|ando)(?: de)?) )?(?:um |uma )?(?=(?:atestado|encaminhamento|retorno|pedido de|receita de|encaixe|declaracao de comparecimento|volt(?:a|ar) (?:em|daqui))\b)/.exec(s)
    ?? /^((?:(?:a|o|dona|seu) )*(?:[a-z]+ ){1,3}?)(?:quer|precisa|vai|pediu para) (?=(?:(?:re|des)?marcar|cancelar|mudar|trocar|passar|adiar|antecipar|reagendar)\b)/.exec(s);
  if (!m) return null;
  const antes = m[1]!.trim().split(' ').filter((w) => !VAZIAS.has(w) && !TITULO.has(w));
  if (!antes.length && !ELA.test(s)) return null;
  const f = intento(s.slice(m[0].length), c);
  const p = f && monta(f, pedaco.slice(m[0].length), c);
  if (!p) return null;
  if (!p.quem && !p.dela) {
    const r = new Riscada(pedaco.slice(0, m[0].length));
    dequem(r, p);
  }
  return { ...p, frase: pedaco.trim() };
}
/** O que muda de um pedido para o outro: "para as 15h", "na sexta", "com o Davi", "é retorno". */
export type Ajuste = Pick<Passo, 'dia' | 'ate' | 'hora' | 'fim' | 'turno' | 'perto' | 'prof' | 'qual' | 'area' | 'tipo' | 'encaixe'>;
const NO_AR = /\b(?:muda\w*|troca\w*|troque|passa\w*|passe|remarca\w*|poe|ponha|bot[ae]\w*|coloca\w*|coloque|deixa|deixe|fica|melhor|na verdade|alias|entao|nao|sim|ok|certo|isso|seja|pode ser|ser|e se for|se for|e|mas|so que|agora|tem que ser|quero|horario|hora|dia|dela|dele|ela|ele|esse|essa|o mesmo|a mesma|mesmo|mesma|para|pra|pro|com|as|a|o|n[ao]|de|d[ao]|mais|cedo|tarde|por favor|tambem)\b/g;
/** Lê a frase como emenda do que já está na mesa. Sobrou palavra que não é emenda: não é uma, e devolve nulo. */
export function ajuste(frase: string, c: Contexto): Ajuste | null {
  const dita = emenda(arruma(frase).replace(/[?!.]+\s*$/, ''), c.hoje, c.minuto);
  if (dita.solta) return null;
  const r = new Riscada(dita.t);
  const a: Ajuste = {};
  profissional(r, c, a);
  const t = tipoDe(r, c);
  if (t) a.tipo = t;
  especie(r, a);
  Object.assign(a, quandoDito(r, c.hoje, c.minuto));
  if (dita.confere && a.hora) a.hora = { ...a.hora, palpite: true };
  const e = r.pega(/\b(?:de |como |num |um )?encaixe\b/);
  if (e) a.encaixe = { v: true, trecho: e.trecho };
  // "Davi", sozinho, só vale como resposta a "Com quem?": quem chama sabe se perguntou.
  const resta = r.resta.replace(/[|,.;:]+/g, ' ').replace(NO_AR, ' ').trim();
  return Object.keys(a).length && !resta ? a : null;
}
