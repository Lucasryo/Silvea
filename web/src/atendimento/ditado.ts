/** Do que a voz entendeu para o que se escreve: pontuação falada vira sinal, e o trecho se encaixa no texto. */
export type Ordem = 'lacuna' | 'apaga';

const SINAIS: [RegExp, string][] = [
  [/(?:novo|outro|próximo) parágrafo/, '\n\n'],
  [/(?:nova|outra|próxima) linha/, '\n'],
  [/ponto e vírgula/, ';'],
  [/ponto final/, '.'],
  [/(?:ponto de )?interrogação/, '?'],
  [/(?:ponto de )?exclamação/, '!'],
  [/vírgula/, ','],
  [/reticências/, '...'],
  [/abre parênteses/, '('],
  [/fecha parênteses/, ')'],
];
/** "Levou dois pontos na testa", "ponto doloroso" e "dói neste ponto" são consulta, não pontuação. */
const PONTOS = /(?<!(?<!\p{L})(?:com|de|em|por|mais|os|uns|levou|levei|dei|deu|dar|fez|fiz|tirou|tirei|retirou|retirei|retirar|tirar|são|foram|tem)\s)(?<!\p{L})dois pontos(?!\p{L})(?!\s+(?:de|na|no|nas|nos|em|do|da)(?!\p{L}))/giu;
const PONTO = /(?<!(?<!\p{L})(?:o|um|no|do|ao|ou|este|esse|neste|nesse|deste|desse|aquele|naquele|mesmo|outro|cada|único|primeiro|segundo|algum|nenhum|qual|que|com|em)\s)(?<!\p{L})ponto(?!\p{L})(?!\s+(?:de|do|da|no|na|nos|nas|em|dolorido|doloroso|sensível|gatilho|fixo|preto|branco|vermelho|avermelhado|escuro|cego|único|crítico|cirúrgico)(?!\p{L}))/giu;

export function ordemDe(dito: string): Ordem | null {
  const t = dito.trim().toLowerCase().replace(/[.!]$/, '');
  if (/^(?:próxima lacuna|próximo campo|próximo espaço)$/.test(t)) return 'lacuna';
  return /^(?:apaga|apagar|desfaz|desfazer) (?:isso|isto|essa frase|a última)$/.test(t) ? 'apaga' : null;
}

/** `antes` e `depois` são o texto em volta do cursor: dizem se entra espaço e se começa com maiúscula. */
export function pontua(dito: string, antes = '', depois = ''): string {
  let t = dito.trim().replace(/[ \t]+/g, ' ');
  if (!t) return '';
  // Letra com acento não faz borda de palavra: a borda é escrita à mão.
  for (const [re, s] of SINAIS) t = t.replace(new RegExp(`(?<![\\p{L}\\d])${re.source}(?![\\p{L}\\d])`, 'giu'), s);
  // No começo do texto, "ponto" não fecha frase nenhuma.
  const fecha = /[\p{L}\d)]\s*$/u.test(antes);
  t = t.replace(PONTOS, ':').replace(PONTO, (p, onde: number) => (onde || fecha ? '.' : p));
  t = t
    .replace(/(\d) ?, ?(?=\d)/g, '$1,')
    .replace(/[ \t]+([.,;:?!)])/g, '$1')
    .replace(/\(\s+/g, '(')
    .replace(/[ \t]*\n[ \t]*/g, '\n')
    .replace(/([.?!;:)])(?=\p{L})/gu, '$1 ')
    .replace(/,(?=\p{L})/gu, ', ');
  const maiuscula = (x: string): string => x.toLocaleUpperCase('pt-BR');
  t = t.replace(/((?:[.?!]\s+|\n\s*))(\p{Ll})/gu, (_, a: string, b: string) => a + maiuscula(b));
  if (/(?:^|[.?!]\s*|\n\s*)$/.test(antes)) t = t.replace(/^\p{Ll}/u, maiuscula);
  if (antes && !/[\s(]$/.test(antes) && !/^[.,;:?!)\n]/.test(t)) t = ` ${t}`;
  if (/^[\p{L}\d]/u.test(depois) && !/[\s(]$/.test(t)) t += ' ';
  return t;
}
