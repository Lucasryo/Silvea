/** Os exames que se pedem no consultório, e a frase que é só o pedido deles. Um lugar só: servem-se daqui a margem da consulta, a receita e o Assistente. */
export const EXAMES = 'hemogram\\w*|glicemi\\w*|glicada|hemoglobina\\w*|hba1c|tsh|t4|t3|colesterol|lipid\\w*|perfil lipidico|triglicer\\w*|urin\\w+|eas|urocultura|creatinina|ureia|acido urico|tgo|tgp|gama ?gt|raios?[- ]?x|rx|radiografia\\w*|ultrass?o\\w*|usg|ressonanci\\w*|tomografi\\w*|ecg|eletrocardiogram\\w*|eletro|ecocardiogram\\w*|teste ergometrico|mamografia|endoscopia|colonoscopia|densitometria|vitamina b12|vitamina d|ferritina|pcr|psa|beta hcg|holter|espirometria|panoramica|periapical|parasitologico|coagulograma|audiometria';
const PARTE = '(?:d[aeo]s? )?(?:abdomen?|torax|cranio|face|seios da face|pelve|coluna|lombar|cervical|toracica|lombossacra|joelhos?|ombros?|quadril|punhos?|tornozelos?|cotovelos?|maos?|pes?|pernas?|coxas?|mamas?|tireoide|prostata|rins|carotidas|vias urinarias)';
/** O que completa o nome do exame sem dizer resultado. */
export const QUAL = `(?: (?:${PARTE}|e (?:fracoes|vias urinarias)|pa e perfil|com contraste|completo|total|livre|glicada|serica|tipo 1|(?:em|de) jejum|de repouso|de controle|de rotina|de 24 ?h(?:oras)?|transvaginal|pelvic[ao]|abdominal|morfologic[ao]|obstetric[ao]|bilateral|direit[ao]|esquerd[ao]))*`;
const ARTIGO = '(?:(?:os|as|o|a|um|uma|nov[oa]s?|exames? de) )*';
const LISTA = `${ARTIGO}(?:${EXAMES})\\b${QUAL}(?:(?: ?[,+] ?(?:e )?| e )${ARTIGO}(?:${EXAMES})\\b${QUAL})*`;
const QUANDO = '(?: (?:hoje|amanha|(?:em|daqui a) (?:\\d{1,2}|uma?|dois|duas|tres|seis) (?:dias?|semanas?|mes|meses)|(?:para|antes d)[eo]? ?(?:[oa] )?(?:proxim[oa] )?(?:retorno|consulta)))?';
const VERBO = '(?:(?:vou |preciso |favor )?(?:pedir|solicitar|colher|coletar|repetir|agendar|realizar|fazer|marcar) |(?:peco|solicito|repito|colho) )';
/** Só o pedido, do começo ao fim: "hemograma e TSH", "colher lipidograma". Com qualquer outra palavra, como "normal" ou um número, é resultado. */
export const SO_PEDIDO = new RegExp(`${VERBO}?(${LISTA})${QUANDO}(?= *(?:$|[,;.]))`, 'y');
/** Antes do pedido, no mesmo lugar: exame já feito, que a lista continua contando. */
export const JA_FEITO = new RegExp(`\\b(?:tra[zg]\\w*|trouxe\\w*|feit[oa]s?|result\\w*|laudos?|exames?|${EXAMES})\\b`);
