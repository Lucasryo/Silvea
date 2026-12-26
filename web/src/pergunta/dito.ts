/**
 * "Posso dar amoxicilina para a Nair?", "o que preciso saber do Lucas?". As duas perguntas falam de alguém ou de
 * alguma coisa pelo nome, e por isso se leem pela frase inteira: palavra solta nunca decide aqui. O texto chega sem
 * acento e sem pontuação. Nome vazio é "ela", "dele", "o paciente": quem está na conversa ou na tela.
 */
export interface DeRemedio { nome: string; quem: string; quer: 'posso' | 'dose' | 'junto' | 'usa' | 'geral' }
export interface DePessoa { quem: string; quer: 'tudo' | 'deve' | 'alergia' | 'veio' | 'volta' }

const X = "([a-z][a-z0-9' -]{2,48}?)", Q = "([a-z][a-z' -]{1,48}?)";
const A = '(?:a |o |as |os )?', DE = '(?:d[aeo]s?|sobre)(?: a| o)?';
const r = (t: string): RegExp => new RegExp(`^${t}$`);
/** Dia, dinheiro e agenda nunca são remédio nem gente. */
const NAO = /^(?:(?:o |a )?(?:dia|semana|mes|ano|caixa|agenda|hoje|amanha|ontem|manha|tarde|noite|clinica|estoque|equipe|financeiro|dinheiro|quem|alguem|ninguem|gente|qual|quais|quant[oa]s?|proxim[oa]|dra?|enf|alta|desconto|atestado|baixa|encaixe|retorno|aviso|recado|pix|nota|recibo|horario|vaga|sala|convenio|comprovante|parcela|sistema|silvea|remedio|medicamento|segunda|terca|quarta|quinta|sexta|sabado|domingo)\b)/;
const DIA = /\b(?:amanha|hoje|ontem|segunda|terca|quarta|quinta|sexta|sabado|domingo|semana|\d{1,2}h|as \d)\b/;
const quem = (t = ''): string => (/^(?:el[ae]|(?:ess[ea] |est[ea] |minha |meu )?(?:pacientes?|animal|bicho|cliente))$/.test(t.trim()) ? '' : t.replace(/^(?:paciente|animal) /, '').trim());

type LeRemedio = [DeRemedio['quer'], RegExp, x: 0 | 1 | 2, q?: 1 | 2];
const REMEDIO: LeRemedio[] = [
  ['junto', r(`.*\\b(?:interag\\w*|interac\\w+)\\b.*`), 0],
  ['junto', r('(?:posso |pode |da para |da pra )?(?:misturar|associar|juntar) .+'), 0],
  ['posso', r(`(?:eu )?(?:posso|pode|devo|da (?:para|pra)|tem problema(?: em)?) (?:dar|receitar|prescrever|passar|indicar|aplicar|administrar) ${A}${X}(?: (?:para|pra|pro|com|na|no|em) ${A}${Q})?`), 1, 2],
  ['posso', r(`${A}${Q} (?:pode|poderia) (?:tomar|usar|receber) ${A}${X}`), 2, 1],
  ['posso', r(`${A}${Q} (?:tem|e) (?:alguma )?(?:alergia|alergic[ao]) (?:a|ao|de|com) ${X}`), 2, 1],
  ['dose', r(`(?:qual (?:e |seria )?(?:a )?)?(?:dose|dosagem|posologia)(?: maxima| minima| certa| usual| pediatrica| infantil| adulta)? (?:de|do|da) ${X}(?: (?:para|pra|em) .+)?`), 1],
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
    const nome = (x ? (m[x] ?? '') : '').replace(/^(?:remedio|medicamento) /, '').replace(/ de (?=\d)/, ' ').trim();
    const dela = q ? (m[q] ?? '') : '';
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
  ['deve', r(`(?:quanto (?:que |e que )?)?${A}${Q} (?:nos )?(?:deve|esta devendo|tem (?:algo|alguma coisa|alguma conta|conta) (?:em aberto|atrasad[ao]|vencid[ao]|(?:para|pra) pagar))(?: algo| alguma coisa| quanto| aqui)?`)],
  ['alergia', r(`(?:quais |qual |ver |tem )?(?:e |sao )?${A}alergias? ${DE} ${Q}`)],
  ['alergia', r(`${A}${Q} (?:tem|e) (?:alguma )?(?:alergias?|alergic[ao])(?: a algo| a alguma coisa)?`)],
  ['veio', r(`quando (?:foi )?(?:que )?${A}${Q} (?:veio|esteve aqui|passou aqui|foi atendid[ao])(?: aqui)?(?: (?:por|pela) ultim[ao] (?:vez)?)?`)],
  ['veio', r(`(?:quando foi |qual foi )?(?:a )?ultima (?:vez|visita|consulta|sessao|vinda) ${DE} ${Q}`)],
  ['volta', r(`quando (?:e que |que )?${A}${Q} (?:volta|retorna|vem|tem (?:horario|consulta|sessao))`)],
  ['volta', r(`(?:quando e |qual e |quando sera )?(?:a )?proxima (?:consulta|sessao|visita) ${DE} ${Q}`)],
];
export function dePessoa(t: string): DePessoa | null {
  for (const [quer, regra] of PESSOA) {
    const m = regra.exec(t);
    if (!m) continue;
    const q = m[1] ?? '';
    return NAO.test(q) || DIA.test(q) ? null : { quer, quem: quem(q) };
  }
  return null;
}
