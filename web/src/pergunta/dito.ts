/**
 * "Posso dar amoxicilina para a Nair?", "o que preciso saber do Lucas?". As duas perguntas falam de alguém ou de
 * alguma coisa pelo nome, e por isso se leem pela frase inteira: palavra solta nunca decide aqui. O texto chega sem
 * acento e sem pontuação. Nome vazio é "ela", "dele", "o paciente": quem está na conversa ou na tela.
 */
export interface DeRemedio { nome: string; quem: string; quer: 'posso' | 'dose' | 'junto' | 'usa' | 'geral' }
export interface DePessoa { quem: string; quer: 'tudo' | 'deve' | 'alergia' | 'veio' | 'volta' | 'anota' | 'hoje' | 'confirmou' | 'pagou' | 'telefone' | 'convenio' | 'exames' | 'recibo'; /** "Quanto pagou": a soma do período, e não se pagou a visita. */ quanto?: true; /** O que a frase diz que dá alergia, quando ela conta em vez de perguntar. */ alergias?: string[] }

const X = "([a-z][a-z0-9' -]{2,48}?)", Q = "([a-z][a-z' -]{1,48}?)";
const A = '(?:a |o |as |os )?', DE = '(?:d[aeo]s?|sobre)(?: a| o)?';
const r = (t: string): RegExp => new RegExp(`^${t}$`);
/** Dia, dinheiro e agenda nunca são remédio nem gente. */
const NAO = /^(?:(?:o |a )?(?:dia|semana|mes|ano|caixa|agenda|hoje|amanha|ontem|manha|tarde|noite|clinica|estoque|equipe|financeiro|dinheiro|quem|alguem|ninguem|gente|qual|quais|quant[oa]s?|proxim[oa]|dra?|enf|alta|desconto|atestado|baixa|encaixe|retorno|aviso|recado|pix|nota|recibo|horario|vaga|sala|convenio|comprovante|parcela|sistema|silvea|remedio|medicamento|segunda|terca|quarta|quinta|sexta|sabado|domingo)\b)/;
const DIA = /\b(?:amanha|hoje|ontem|segunda|terca|quarta|quinta|sexta|sabado|domingo|semana|\d{1,2}h|as \d)\b/;
/** "Alergia a quê?", "a algum remédio?": a pergunta é da alergia, e não de um remédio chamado "quê". */
const QUE = '(?:(?:a |de |do |com |em )?(?:que|o que|qual|quais|algo|alguma coisa|nada|remedios?|medicamentos?|algum (?:remedio|medicamento))(?: (?:remedios?|medicamentos?|coisas?))?)';
/** "Para criança", "para dor": a dose é para um caso, e não para alguém com ficha. */
const CASO = /^(?:criancas?|bebes?|recem.*|adult\w*|idos\w*|gestantes?|gravidas?|lactantes?|homem|mulher|filhotes?|cao|caes|cachorros?|gatos?|dor\b.*|febre\b.*|infec\w+.*|tosse\b.*|uso\b.*|tomar|dar|\d.*|quem .*|um .*|uma .*)$/;
const quem = (t = ''): string => (/^(?:el[ae]|(?:ess[ea] |est[ea] |minha |meu )?(?:pacientes?|animal|bicho|cliente))$/.test(t.trim()) ? '' : t.replace(/^(?:(?:meu|minha) )?(?:paciente|animal|cliente|cachorr[oa]|cao|cadela|gat[oa]|seu|dona|senhora?) (?=\w)/, '').trim());

const DOSE = '(?:dose|dosagem|posologia)(?: maxima| minima| certa| usual| ideal| correta| pediatrica| infantil| adulta)?';
type LeRemedio = [DeRemedio['quer'], RegExp, x: 0 | 1 | 2, q?: 1 | 2];
const REMEDIO: LeRemedio[] = [
  ['junto', r(`.*\\b(?:interag\\w*|interac\\w+)\\b.*`), 0],
  ['junto', r('(?:posso |pode |da para |da pra )?(?:misturar|associar|juntar) .+'), 0],
  ['posso', r(`(?:eu )?(?:posso|pode|devo|da (?:para|pra)|tem problema(?: em)?) (?:dar|receitar|prescrever|passar|indicar|aplicar|administrar) ${A}${X}(?: (?:para|pra|pro|com|na|no|em) ${A}${Q})?`), 1, 2],
  ['posso', r(`${A}${Q} (?:pode|poderia) (?:tomar|usar|receber) ${A}${X}`), 2, 1],
  ['posso', r(`${A}${Q} (?:tem|e) (?:alguma )?(?:alergia|alergic[ao]) (?:a|ao|de|do|da|com) (?!${QUE}$)${X}`), 2, 1],
  ['posso', r(`${A}${X} (?:faz mal|e perigos[oa]|tem problema) (?:para|pra|pro) ${A}${Q}`), 1, 2],
  ['dose', r(`(?:qual (?:e |seria )?(?:a )?)?${DOSE} ${DE} ${X}(?: (?:para|pra|pro|em|na|no) ${A}(.{2,48}))?`), 1, 2],
  ['dose', r(`(?:qual (?:e |seria )?(?:a )?)?${DOSE} (?:para|pra|pro) ${A}(.{2,48}?) (?:de|do|da) ${X}`), 2, 1],
  ['dose', r(`quant[oa]s? (?:(?:mg|ml|mcg|ui|g|gotas?|comprimidos?|capsulas?|miligramas|mililitros|ampolas?|jatos?) (?:de |do |da )?|de )${X}(?: (?:eu )?(?:posso |devo |pode |tenho que )?(?:dar|dou|receito|receitar|prescrevo|prescrever|passo|passar))?(?: (?:para|pra|pro|na|no) ${A}(.{2,48}))`), 1, 2],
  ['usa', r(`(?:o que|que remedios?|quais (?:os )?(?:remedios|medicamentos)) ${A}${Q} (?:toma|usa|esta (?:tomando|usando))`), 0, 1],
  ['usa', r(`(?:quais |ver |lista de )?(?:os |sao os )?(?:remedios|medicamentos|medicacoes) (?:em uso )?${DE} ${Q}(?: em uso)?`), 0, 1],
  ['geral', r(`(?:me )?(?:mostra |abre |ver |cade |quero )?(?:a )?bula ${DE} ${X}`), 1],
  ['geral', r(`${A}${X} e (?:um |uma )?(?:remedio )?(?:controlad[oa]|antibiotico|tarja preta)`), 1],
  ['geral', r(`${A}${X} (?:precisa|pede|exige|sai com|sai em) (?:de )?(?:receita|notificacao|talonario|retencao)(?: \\w+)?`), 1],
  ['geral', r(`(?:para|pra) que serve ${A}${X}`), 1],
  ['geral', r(`(?:quais (?:as |sao as )?)?apresentac\\w+ ${DE} ${X}`), 1],
  ['geral', r(`(?:(?:tenho )?(?:uma )?duvida|informac\\w+|ajuda|me ajuda|fala|me fala) (?:com|de|do|sobre|no) (?:o )?(?:remedio|medicamento) (?:de |do |da )?${X}`), 1],
];
export function deRemedio(t: string): DeRemedio | null {
  if (DIA.test(t)) return null;
  for (const [quer, regra, x, q] of REMEDIO) {
    const m = regra.exec(t);
    if (!m) continue;
    // "Bula da dipirona pro Thor": o que vem depois de "para" é de quem, e não o nome do remédio.
    const [dito, , depois] = (x ? (m[x] ?? '') : '').split(/ (para|pra|pro)(?: [oa])? /);
    const nome = dito!.replace(/^(?:remedio|medicamento) /, '').replace(/ de (?=\d)/, ' ').trim();
    let dela = (q ? (m[q] ?? '') : '') || (depois ?? '');
    if (quer === 'dose' && CASO.test(dela)) dela = '';
    if (NAO.test(nome) || NAO.test(dela)) return null;
    return { quer, nome, quem: quem(dela) };
  }
  return null;
}

const PESSOA: [DePessoa['quer'], RegExp][] = [
  ['tudo', r(`(?:me )?(?:da |de |faz |faca |mostra |manda |quero |ver )?(?:o |um )?(?:resumo|panorama|quadro geral) ${DE} ${Q}`)],
  ['tudo', r(`o que (?:eu )?(?:preciso|devo|tenho que|tem que|tem para|e bom|e importante) saber ${DE} ${Q}`)],
  ['tudo', r(`(?:me )?(?:fala|conta|diz)(?: tudo)? ${DE} ${Q}`)],
  ['tudo', r(`(?:me )?(?:antes d[aeo]|prepara(?: para)?) ${A}(?:consulta|sessao|visita|atendimento) (?:d[aeo]|com)(?: a| o)? ${Q}`)],
  ['tudo', r(`quem e ${A}${Q}`)],
  ['deve', r(`(?:quanto (?:que |e que )?)?${A}${Q} (?:nos )?(?:deve|(?:es)?ta devendo|tem (?:algo|alguma coisa|alguma conta|conta) (?:em aberto|atrasad[ao]|vencid[ao]|(?:para|pra) pagar))(?: algo| alguma coisa| quanto| aqui)?`)],
  ['alergia', r(`(?:quais |qual |ver |tem )?(?:e |sao )?${A}alergias? ${DE} ${Q}`)],
  ['alergia', r(`(?:a |de |do )?que(?: remedios?)? ${A}${Q} (?:tem alergias?|e alergic[ao])`)],
  ['alergia', r(`${A}${Q} (?:tem|e) (?:alguma )?(?:alergias?|alergic[ao])(?: ${QUE})?`)],
  ['alergia', r(`(?:quais |qual |que )(?:as |a )?alergias? (?:que )?${A}${Q} tem`)],
  // Sem dizer de quem: é de quem está na conversa ou na tela.
  ['alergia', r(`(?:(?:e |ver )?(?:tem |ha |quais |qual )?(?:e |sao )?(?:a |as |alguma )?alergias?|(?:e )?alergic[ao])(?: ${QUE})?`)],
  ['veio', r(`quando (?:foi )?(?:que )?${A}${Q} (?:veio|esteve aqui|passou aqui|foi atendid[ao])(?: aqui)?(?: (?:por|pela) ultim[ao] (?:vez)?)?`)],
  ['veio', r(`(?:quando foi |qual foi )?(?:a )?ultima (?:vez|visita|consulta|sessao|vinda) ${DE} ${Q}`)],
  ['volta', r(`quando (?:e que |que )?${A}${Q} (?:volta|retorna|vem|tem (?:horario|consulta|sessao))`)],
  ['volta', r(`(?:quando e |qual e |quando sera )?(?:a )?proxima (?:consulta|sessao|visita) ${DE} ${Q}`)],
  ['volta', r(`(?:quando|(?:em |a )?que (?:dia|horas)) (?:e|sera|ficou|ta|esta)(?: marcad[ao])? (?:a |o )?(?:proxima? )?(?:consulta|sessao|visita|horario|retorno) ${DE} ${Q}`)],
  ['volta', r(`(?:em |a )?que (?:dia|horas) ${A}${Q} (?:vem|volta|retorna|tem (?:horario|consulta|sessao))`)],
  ['telefone', r(`(?:(?:qual|me (?:da|passa|diz)|passa|cade) (?:e )?)?(?:o )?(?:telefone|celular|whats\\w*|zap|numero|contato) ${DE} ${Q}`)],
  ['convenio', r(`(?:(?:qual|que) (?:e )?)?(?:o )?(?:convenio|plano(?: de saude)?) ${DE} ${Q}`)],
  ['convenio', r(`(?:qual|que) (?:o )?(?:convenio|plano) ${A}${Q} (?:tem|usa)`)],
  ['exames', r(`(?:me )?(?:mostr\\w+|ver?|abr\\w+|quero(?: ver)?|cade|lista|quais (?:sao|foram)?|traz)? ?(?:os |o )?(?:ultimos? |resultados? d[eo]s? )*(?:exames|resultados?) d[ao] ${Q}`)],
  // O recibo nasce de um pagamento: a resposta traz os pagamentos dela para escolher.
  ['recibo', r(`(?:me )?(?:imprim\\w+|emit\\w+|ger\\w+|tir\\w+|faz\\w*|faca|da|ver?|mostr\\w+|quero|preciso d[eo]|segunda via d[eo])? ?(?:o |um |a )?(?:segunda via d[eo] )?recibos? (?:d[ao]|para|pra|pro)(?: [ao])? ${Q}`)],
  ['pagou', r(`quanto (?:foi que |e que |que )?${A}${Q} (?:ja |nos )*pagou(?: .{2,40})?`)],
];
/** "A Nair já chegou?": só com a interrogação. Sem ela, quem fala está contando. */
const COM_SINAL: [DePessoa['quer'], RegExp][] = [
  ['hoje', r(`${A}${Q} (?:ja |nao )*(?:cheg(?:ou|aram)|veio|faltou|apareceu|esta (?:aqui|na recepcao|esperando)|ta (?:aqui|na recepcao|esperando)|foi atendid[ao])(?: hoje| mesmo| na consulta)?`)],
  ['hoje', r(`(?:ja )?(?:chegou|veio|faltou) ${A}${Q}`)],
  ['volta', r(`${A}${Q} (?:(?:vem|volta)|tem (?:horario|consulta|sessao) marcad[ao])(?: .{2,30})?`)],
  ['confirmou', r(`${A}${Q} (?:ja |nao )*(?:confirmou|esta confirmad[ao]|ta confirmad[ao])(?: (?:a )?(?:presenca|consulta|sessao|horario))?`)],
  ['confirmou', r(`(?:ja )?confirmou ${A}${Q}`)],
  ['pagou', r(`${A}${Q} (?:ja |nao )*(?:pagou|acertou|quitou)(?: (?:a )?(?:consulta|sessao|visita|hoje|tudo))*`)],
  ['pagou', r(`(?:ja )?pagou ${A}${Q}`)],
];
/** "A Ana é alérgica a penicilina", "anota alergia a dipirona na ficha da Nair": quem fala conta, e não pergunta. */
const NA_FICHA = '(?: (?:e )?(?:registr|anot|guard|marc|coloc|bot)[a-z]*(?: (?:ai|isso|pra mim|(?:na|no) (?:ficha|cadastro|prontuario)))*)?';
const MANDA = '(?:(?:registr|anot|guard|coloc|adicion|inclu|bot|poe|ponha)[a-z]* (?:ai )?)';
const CONTA: [RegExp, q: 1 | 2, x: 1 | 2][] = [
  [r(`${MANDA}?(?:que )?${A}${Q} (?:tem|e) (?:(?:uma|muita) )?(?:alergia|alergic[ao]) (?:a|ao|aos|as|de|do|da|com) (?!${QUE}$)${X}${NA_FICHA}`), 1, 2],
  [r(`${MANDA}(?:uma? |a )?alergia (?:a|ao|aos|as|de) ${X} (?:(?:na|no) (?:ficha|cadastro|prontuario) )?(?:d[aeo]|para|pra|pro|n[ao])(?: [ao])? ${Q}`), 2, 1],
  [r(`${MANDA}(?:uma? |a )?alergia (?:a|ao|aos|as|de) ()${X}`), 1, 2],
];
export function contaAlergia(t: string): DePessoa | null {
  for (const [regra, q, x] of CONTA) {
    const m = regra.exec(t);
    if (!m || NAO.test(m[q]!) || NAO.test(m[x]!) || /^(?:quem|se|sera|quais|qual|que)\b/.test(m[q]!)) continue;
    return { quer: 'anota', quem: quem(m[q]), alergias: m[x]!.split(/ (?:e|ou) (?:(?:a|ao|aos|as) )?/).map((y) => y.trim()).filter(Boolean) };
  }
  return null;
}
export function dePessoa(t: string, comSinal = false): DePessoa | null {
  for (const [quer, regra] of comSinal ? [...PESSOA, ...COM_SINAL] : PESSOA) {
    const m = regra.exec(t);
    if (!m) continue;
    const q = m[1] ?? '';
    return NAO.test(q) || DIA.test(q) ? null : { quer, quem: quem(q), ...(t.startsWith('quanto') && quer === 'pagou' && { quanto: true as const }) };
  }
  return null;
}
