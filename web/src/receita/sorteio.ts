/**
 * Textos de consulta montados por sorteio, com a resposta certa de cada pedaço. Só os testes usam: serve para a leitura não
 * depender de uma coleção de frases. Os remédios, as doses e as doenças são peças de montar, nunca um tratamento.
 */
export interface Certo { nome: string; /** O que tem de estar no papel deste, e em nenhum outro. */ como: string }
export interface Montado { texto: string; itens: Certo[]; /** Nomes que não entram na receita. */ fora: string[]; /** Números que têm de aparecer sem ir ao papel. */ vistos: string[]; /** Escritos e corrigidos: só entram depois da resposta. */ presos: string[]; /** Tem trecho com duas leituras: perguntar é o certo. */ duas: boolean }

export function dado(semente: number): () => number {
  let a = semente >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let x = Math.imul(a ^ (a >>> 15), 1 | a);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}
const SABIDOS = 'amoxicilina,dipirona,losartana,omeprazol,sertralina,metformina,prednisona,loratadina,ibuprofeno,azitromicina,enalapril,clonazepam,furosemida,cefalexina,naproxeno,paracetamol,atenolol,fluoxetina,ciprofloxacino,sinvastatina,hidroclorotiazida,captopril,anlodipino,levotiroxina,alopurinol,pantoprazol,rivaroxabana,venlafaxina'.split(',');
const INVENTADOS = 'Zarbinol,Trevoxan,Melcorate,Quintarex,Dolvicam,Nefrolat,Cardizepo,Brontivel,Ostelium,Gastrivon'.split(',');
const TAMANHO = ['10 mg', '25mg', '50 mg', '75 mg', '100 mg', '500 mg', '850mg', '1 g', '40 mg', '20mg', '0,5 mg', '12,5 mg'];
const DOSE = ['1 comprimido', '1 cp', '2 comprimidos', 'meio comprimido', '1 cápsula', '1cp', 'um comprimido'];
const VEZES = ['de 8/8h', '12/12h', 'de 6 em 6 horas', '1x ao dia', '2x/dia', 'à noite', 'pela manhã', 'a cada 12 horas', 'ao deitar', 'em jejum', 'três vezes ao dia', '1-0-1'];
const PRAZO = ['por 7 dias', 'por 5 dias', '10 dias', 'por 3 meses', 'por 14 dias', 'por duas semanas'];
const SE = ['se dor', 'se febre', 'se náusea', 'se necessário', 'em caso de dor'];
const RABO = ['. Início amanhã', '. De estômago vazio', '. Guardar na geladeira', '. Suspender se FC menor que 50', '; se glicemia < 100, não aplicar', '. Não tomar com álcool', '; máximo 4 por dia', '. Se não melhorar, dobrar a dose', ', após as refeições', '; depois 1 comprimido por dia por 30 dias', '. Repetir em 15 dias se precisar', ' com bastante água', '. Tomar longe do leite', ', não exceder 3 dias', '. Em seguida, 2 cp por dia por 4 dias'];
const ANTES_SE = ['se dor', 'se febre', 'se vômito', 'se insônia', 'caso tenha dor', 'quando houver enjoo'];
const USA = ['Em uso de', 'Já toma', 'Usa', 'Mantenho', 'Segue com', 'Faz uso de'];
const PAROU = ['Suspendo', 'Parou', 'Suspenso', 'Não tolerou', 'Interrompeu'];
const CONTA = ['Já usou', 'Tomou', 'Usou'];
const PARENTE = ['Mãe usa', 'Marido toma', 'Pai usa'];
const ALERGIA = ['Alérgica a', 'Alergia a', 'Refere alergia a'];
const QUEIXA = ['Dor lombar há 3 dias', 'Tosse seca há 2 semanas', 'PA 140x90', 'FC 72', 'Febre 38,5', 'Peso 70 kg', 'Glicemia 110', 'Sem queixas', 'HAS e DM2', 'Exame físico sem alterações', 'Paciente em bom estado'];
const FIM = ['Retorno em 30 dias', 'Solicito hemograma', 'Atestado de 2 dias', 'Retorno com exames', 'Oriento repouso', 'Encaminho ao cardiologista'];
const DITO = ['dez miligramas', 'cinquenta miligramas', 'quinhentos miligramas', 'vinte e cinco miligramas'];
const MEIO = ['HD: amigdalite', 'A: rinite alérgica', 'EF: sem alterações', 'Nega alergia a medicamentos', 'Nega comorbidades', 'S: tosse há 4 dias', 'O: PA 120x80, FC 80', 'HMA: piora à noite'];
const MANDA = ['Prescrevo', 'Receito', 'Inicio', 'CD:', 'Conduta:', 'Rx:', 'Receita:', 'P:', 'Prescrito'];

export function monta(semente: number): Montado {
  const r = dado(semente), um = <T>(v: T[]): T => v[Math.floor(r() * v.length)]!, p = (x: number): boolean => r() < x;
  const livres = [...SABIDOS, ...(p(0.3) ? INVENTADOS : [])].sort(() => r() - 0.5), pega = (): string => livres.pop()!;
  const itens: Certo[] = [], fora: string[] = [], vistos: string[] = [], presos: string[] = [];
  let duas = false, t = '';
  const ruim = (x: string): string => (p(0.15) ? x.replace(/ (?=(?:mg|g)\b)/, '') : x);
  const junta = (x: string): void => { t += (t ? um(['. ', '.\n', '\n', '. ', '\n\n']) : '') + x; };
  const deFora = (): void => {
    const n = pega(), com = p(0.5) ? ` ${um(TAMANHO)}` : '';
    fora.push(n);
    junta(`${um(um([USA, PAROU, CONTA, PARENTE, ALERGIA]))} ${n}${com}`);
  };
  if (p(0.5)) junta(um(QUEIXA));
  while (p(0.2)) junta(um(MEIO));
  if (p(0.15)) { const a = pega(), b = pega(); fora.push(a, b); junta(`${um(['Medicamentos em uso', 'MUC', 'Uso atual'])}: ${a} ${um(TAMANHO)}, ${b} ${um(TAMANHO)} ${um(VEZES)}`); }
  while (p(0.3) && fora.length < 4) deFora();
  const n = 1 + Math.floor(r() * 4), cabeca = um(MANDA), lista = /:$/.test(cabeca);
  let corpo = '';
  for (let k = 0; k < n; k++) {
    const nome = pega(), inventado = /^[A-Z]/.test(nome), tam = p(0.85) || inventado ? ` ${ruim(um(p(0.08) ? DITO : TAMANHO))}` : '';
    let como = [p(0.7) || !tam ? um(DOSE) : '', um(VEZES), p(0.6) ? um(PRAZO) : ''].filter(Boolean).join(' '), antes = '';
    if (p(0.2)) como += ` ${um(SE)}`;
    const ligas = lista ? ['\n', '\n- ', '; ', '. ', ', ', '\n* '] : [', ', ' e ', '. ', '; ', ' mais ', ', e '];
    let liga = k ? um(ligas) : lista ? um([' ', '\n', ' ']) : ' ';
    if (p(0.12)) {
      antes = `${um(ANTES_SE)}, `;
      // Entre duas vírgulas, a condição pode ser de qualquer um dos dois.
      if (k && /^(?:, | mais )$/.test(liga)) duas = true;
      como = `${antes.slice(0, -2)} ${como}`;
    }
    if (k && /^\n[-*] $/.test(liga)) liga = `\n${um(['-', '*', '•', `${k + 1}.`, `${k + 1})`])} `;
    // "De 50 para 75 mg": só o novo vai ao papel.
    const era = tam && p(0.06) ? `de 5${k} ` : '';
    if (era) vistos.push(`5${k}`);
    let texto = `${nome}${era ? ` ${era}para` : ''}${tam}${p(0.1) ? ':' : p(0.1) ? ',' : ''} ${como.slice(antes ? antes.length - 1 : 0)}`;
    if (p(0.25)) { const x = um(RABO); texto += x; como += ` ${x}`; }
    if (p(0.04)) {
      const novo = um(['12', '21', '18']);
      texto += um([`, digo, ${novo} dias`, `. Errata: ${novo} dias`, `. Corrigindo, ${novo} dias`, `, aliás, ${novo} dias`, `, ou melhor, ${novo} dias`]);
      presos.push(nome);
    }
    corpo += liga + antes + texto;
    itens.push({ nome: `${nome}${tam}`, como });
  }
  junta(cabeca + corpo);
  while (p(0.25)) { if (p(0.5)) deFora(); else junta(um(FIM)); }
  t += p(0.5) ? '.' : '';
  // Pontuação de quem tem pressa.
  if (p(0.1)) t = t.replace(/\. (?=[A-Za-z])/g, '.');
  if (p(0.1)) t = t.replace(/, /g, ' , ');
  if (p(0.1)) t = t.replace(/ /g, () => (r() < 0.1 ? '  ' : ' '));
  if (p(0.05)) t = t.toUpperCase();
  return { texto: t, itens, fora, vistos, presos, duas };
}
