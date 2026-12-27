import { semAcento } from '../nucleo/texto';

/**
 * O pedido que a Silvea não faz por conversa: cadastrar gente, lançar despesa, devolver dinheiro. A frase é uma ordem, e
 * ordem nunca recebe a resposta de uma pergunta: quem lê por cima acharia que foi feito. Aqui se diz onde se faz.
 */
const ORDEM = new RegExp(`^(?:${[
  'cadastr(?:a|ar|e|em)', 'registr(?:a|ar|e)', 'lanc(?:a|ar|e)', 'anot(?:a|ar|e)', 'adicion(?:a|ar|e)', 'acrescent(?:a|ar|e)', 'inclu(?:i|ir|a)', 'cri(?:a|ar|e)', 'abr(?:e|ir|a)', 'fech(?:a|ar|e)', 'pag(?:a|ar|ue)',
  'devolv(?:e|er|a)', 'estorn(?:a|ar|e)', 'reembols(?:a|ar|e)', 'exclu(?:i|ir|a)', 'apag(?:a|ar|ue)', 'delet(?:a|ar|e)', 'remov(?:e|er|a)', 'retir(?:a|ar|e)', 'tir(?:a|ar|e)', 'alter(?:a|ar|e)', 'mud(?:a|ar|e)', 'troc(?:a|ar)', 'troque',
  'edit(?:a|ar|e)', 'atualiz(?:a|ar|e)', 'corrig(?:e|ir)', 'corrija', 'cancel(?:a|ar|e)', 'transfer(?:e|ir)', 'transfira', 'envi(?:a|ar|e)', 'mand(?:a|ar|e)', 'imprim(?:e|ir|a)', 'emit(?:e|ir|a)', 'ger(?:a|ar|e)', 'faz', 'fazer', 'faca',
  'descont(?:a|ar|e)', 'd(?:a|ar|e) (?:um |o |baixa|desconto|\\d+%?)', 'compr(?:a|ar|e)', 'ped(?:e|ir)', 'peca', 'solicit(?:a|ar|e)', 'liber(?:a|ar|e)', 'bloque(?:ia|ar|ie)', 'desbloque(?:ia|ar|ie)', 'confirm(?:a|ar|e)', 'assin(?:a|ar|e)',
  'renov(?:a|ar|e)', 'encerr(?:a|ar|e)', 'inici(?:a|ar|e)', 'comec(?:a|ar|e)', 'arquiv(?:a|ar|e)', 'junt(?:a|ar|e)', 'import(?:a|ar|e)', 'export(?:a|ar|e)', 'baix(?:a|ar|e)', 'coloc(?:a|ar)', 'coloque', 'po(?:e|r|nha)', 'bot(?:a|ar|e)',
  'receb(?:e|er|a)', 'cobr(?:a|ar|e)', 'ativ(?:a|ar|e)', 'desativ(?:a|ar|e)', 'lig(?:a|ar|ue)', 'deslig(?:a|ar|ue)', 'marc(?:a|ar)', 'marque', 'remarc(?:a|ar)', 'desmarc(?:a|ar)', 'agend(?:a|ar|e) [a-z]', 'atend(?:e|er|a)', 'salv(?:a|ar|e)', 'guard(?:a|ar|e)', 'escrev(?:e|er|a)',
  'nov[oa] (?!horari|s\\b)[a-z]+',
].join('|')})(?= |$)`);
/** "Despesa de 50 reais de luz", "devolução de 100 para a Nair": sem verbo, mas com valor, é para lançar. */
const LANCA = /^(?:(?:um|uma|nova?|a|o) )*(?:despesas?|gastos?|entrada|saida|devolucao|estorno|desconto|reembolso|pagamento|conta)\b.*\d+(?:[.,]\d+)?(?: ?(?:reais|real|conto|pila)\b|,\d\d\b|%)|^(?:despesa|entrada|saida|devolucao|estorno|desconto|reembolso) de (?:r\$ ?)?\d/;
const FRENTE = /^(?:(?:por favor|por gentileza|oi|ola|bom dia|boa tarde|boa noite|silvea|entao|ai|agora|voce|pode|poderia|consegue|da para|da pra|quero|queria|gostaria de|preciso|precisa|precisamos|tenho que|temos que|tem que|vamos|vou|me ajuda a|me|a gente|de|tem como|como (?:eu )?(?:faco (?:para|pra) )?|onde (?:eu )?)[, ]*(?<=[, ]))+/;
const ORACAO = /[,;.:]\s+|\s(?:e|entao|ai|depois)\s+/;

const partes = (frase: string): string[] => semAcento(frase).replace(/\s+/g, ' ').split(ORACAO).map((x) => x.trim().replace(FRENTE, '').replace(/[?!.]+$/, ''));
/** A frase manda fazer. "Mostra", "vê" e "me diz" são pergunta: quem pede para ver quer a resposta. */
export function ehOrdem(frase: string): boolean {
  // "Dá para marcar amanhã?" quer saber de vaga.
  if (/\b(?:da|posso|quero|tem como) (?:para |pra )?(?:marcar|agendar|encaixar)\b/.test(semAcento(frase))) return false;
  return partes(frase).some((x) => (ORDEM.test(x) || LANCA.test(x)) && !/^(?:faz|fazer|faca|ger[ae]r?|mand[ae]r?|cri[ae]r?) (?:um |o |a |uma )?(?:resumo|conta de quant|lista)/.test(x));
}

/** De que o pedido fala, e as telas onde se faz, da mais provável para a menos. O que é mais específico vem antes. */
const ONDE: [RegExp, string[], string][] = [
  [/\b(?:usuari[oa]s?|funcionari[oa]s?|equipe|senha|acessos?|permiss\w+|cargos?|colaborador\w*)\b/, ['equipe', 'conta'], 'Quem usa o sistema'],
  [/\bnotas?(?: fisca\w+)?\b|\brecibos?\b|\bnfs?-?e?\b/, ['notas'], 'Nota e recibo'],
  [/\brepasses?\b|\bcomiss\w+\b/, ['repasses'], 'Repasse'],
  [/\borcamentos?\b/, ['orcamentos'], 'Orçamento'],
  [/\bpacotes?\b/, ['pacotes'], 'Pacote'],
  [/\b(?:precos?|servicos?|tabela|reajust\w+|procedimento novo|novo procedimento)\b/, ['servicos'], 'Serviço e preço'],
  [/\b(?:despesas?|gastos?|devol\w+|estorn\w+|reembols\w+|descont\w+|pag(?:a|ar|ue|amento)|receb\w+|cobr\w+|entrada|saida|reais|r\$|boleto|aluguel|luz|agua|salarios?|caixa|parcel\w+|dinheiro|pix)\b/, ['caixa'], 'Dinheiro que entra e que sai'],
  [/\b(?:estoque|material|materiais|compra\w*|luvas?|seringas?|insumos?|fornecedor\w*)\b/, ['estoque'], 'Material'],
  [/\bvacin\w+\b/, ['vacinas', 'pacientes'], 'Vacina'],
  [/\bcirurgi\w+\b/, ['cirurgias', 'agenda'], 'Cirurgia'],
  [/\bintern(?:a|ar|e|acao)\b/, ['internacao'], 'Internação'],
  [/\b(?:exames?|receitas?|prontuario|evolucao|alergias?|anamnese|peso|medidas?|diagnostico|cid)\b/, ['atendimento', 'pacientes'], 'O que é do prontuário'],
  [/\b(?:documentos?|termos?|atestados?|declarac\w+|contratos?|laudos?|encaminhamentos?|modelos?)\b/, ['documentos'], 'Documento'],
  [/\b(?:salas?|motivos?)\b/, ['salas'], 'Sala e motivo'],
  [/\b(?:feriados?|expediente|configura\w+|horario de (?:atendimento|funcionamento))\b/, ['configuracoes'], 'Horário e regra da casa'],
  [/\bconvenios?\b(?!.*\bpacientes?\b)/, ['convenios'], 'Convênio'],
  [/\btutor(?:a|es|as)?\b/, ['tutores', 'pacientes'], 'Tutor'],
  [/\b(?:pacientes?|clientes?|animal|animais|cadastr\w+|ficha|telefone|celular|endereco|nome|cpf|nascimento)\b/, ['pacientes'], 'Cadastro'],
  [/\b(?:recados?|mensage\w+|tarefas?|avis\w+)\b/, ['interno'], 'Recado e tarefa'],
  [/\b(?:agenda\w*|horarios?|consultas?|retornos?|sessao|sessoes|encaixe\w*|marc\w+|remarc\w+|desmarc\w+|atend\w+)\b/, ['agenda'], 'Horário'],
  [/\b(?:relatorios?|planilhas?)\b/, ['relatorios'], 'Relatório'],
];
/** Onde se faz: o assunto e as telas, se a frase disser. */
export function onde(frase: string): { assunto: string; telas: string[] } | null {
  const t = semAcento(frase);
  const x = ONDE.find(([r]) => r.test(t));
  return x ? { assunto: x[2], telas: x[1] } : null;
}
/** As telas que só existem com o módulo, que tem o mesmo nome. Faltou ele, ninguém da clínica abre: pedir a alguém não resolve. */
const DO_MODULO = ['repasses', 'pacotes', 'estoque', 'vacinas', 'internacao'];
/** O que se responde a uma ordem que não se sabe cumprir. `ve` diz se a pessoa abre aquela tela, e `tem`, se a clínica usa o módulo. */
export function naoSei(frase: string, ve: (raiz: string) => string | null, tem: (modulo: string) => boolean = () => true): { texto: string; tela?: { raiz: string; nome: string } } {
  const o = onde(frase);
  if (!o) return { texto: 'Isso eu não sei fazer, e nada foi feito.' };
  for (const raiz of o.telas) {
    const nome = ve(raiz);
    if (nome) return { texto: `Isso eu não sei fazer, e nada foi feito. ${o.assunto} é em ${nome}.`, tela: { raiz, nome } };
  }
  if (o.telas.every((r) => DO_MODULO.includes(r) && !tem(r))) return { texto: `Isso eu não sei fazer, e nada foi feito. ${o.assunto} não está em uso nesta clínica.` };
  return { texto: `Isso eu não sei fazer, e nada foi feito. ${o.assunto} também não faz parte do seu acesso: peça a quem cuida disso.` };
}
