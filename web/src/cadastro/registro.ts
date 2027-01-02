/** O registro no conselho escrito numa linha só. Ninguém corta nem troca número: ou se lê inteiro, ou a tela pergunta. */
export const CONSELHOS = ['CRM', 'CRO', 'COREN', 'CREFITO', 'CRP', 'CRN', 'CRF', 'CREFONO', 'CRBM', 'CREF', 'CRESS', 'CRTR', 'CRMV'];
export const ESTADOS: Record<string, string> = { AC: 'ACRE', AL: 'ALAGOAS', AM: 'AMAZONAS', AP: 'AMAPA', BA: 'BAHIA', CE: 'CEARA', DF: 'DISTRITO FEDERAL', ES: 'ESPIRITO SANTO', GO: 'GOIAS', MA: 'MARANHAO', MG: 'MINAS GERAIS', MS: 'MATO GROSSO DO SUL', MT: 'MATO GROSSO', PA: 'PARA', PB: 'PARAIBA', PE: 'PERNAMBUCO', PI: 'PIAUI', PR: 'PARANA', RJ: 'RIO DE JANEIRO', RN: 'RIO GRANDE DO NORTE', RO: 'RONDONIA', RR: 'RORAIMA', RS: 'RIO GRANDE DO SUL', SC: 'SANTA CATARINA', SE: 'SERGIPE', SP: 'SAO PAULO', TO: 'TOCANTINS' };
/** Como os conselhos de medicina se chamam por lá. */
const REGIONAIS: Record<string, string> = { CREMERJ: 'RJ', CREMESP: 'SP', CREMEB: 'BA', CREMEC: 'CE', CREMERS: 'RS', CREMEPE: 'PE', CREMEGO: 'GO', CREMAM: 'AM', CREMAL: 'AL', CREMESE: 'SE', CREMERN: 'RN', CREMERO: 'RO', CREMESC: 'SC' };
/** A categoria que faz parte do número em alguns conselhos. */
const CATEGORIAS = ['ENF', 'TE', 'TEC', 'AUX', 'AE', 'OBST', 'CD', 'TPD', 'TSB', 'ASB'];
const SOBRA = ['N', 'NO', 'NR', 'NUM', 'NUMERO', 'REGISTRO', 'INSCRICAO', 'E', 'DE', 'DO', 'DA'];

export interface Registro { conselho: string; numero: string; uf: string; /** O que falta dizer. Com isto, nada se guarda. */ pede?: string }

/** Letra no lugar de número: a letra O sozinha, que é quase sempre um zero, e letra colada entre dois números. A mesma
 *  regra de `nucleo::registros::tem_letra_no_lugar`. */
export const letraNoLugar = (numero: string): boolean => /\d[A-Z]+\d|(?<![A-Z])O+(?![A-Z])/.test(numero);

/** A mesma forma que o servidor cobra em `nucleo::registros::registro_certo`. */
export function registroCerto(conselho: string, numero: string, uf: string): boolean {
  const n = numero.replace(/\D/g, '').length, l = numero.replace(/[^A-Z]/g, '').length;
  // No Rio o 52 vem na frente, e o número novo tem sete algarismos e o dígito.
  const rio = conselho === 'CRM' && uf === 'RJ';
  const [maxN, maxL] = rio ? [10, 2] : ['CRM', 'CRMV', 'CRO'].includes(conselho) ? [8, 2] : [12, 4];
  return uf in ESTADOS && /^[0-9A-Z./-]{1,20}$/.test(numero) && !letraNoLugar(numero) && /[1-9]/.test(numero) && n <= maxN && l <= maxL && !(rio && n < 4);
}

/** `casa` é o conselho da profissão da clínica: quem escreve só o número e o estado não repete a sigla. */
export function leRegistro(t: string, casa = ''): Registro {
  const nada = (pede: string): Registro => ({ conselho: '', numero: '', uf: '', pede });
  let s = ` ${t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[\u2010-\u2015\u2212]/g, '-').replace(/[º°ª_]/g, ' ').toUpperCase()} `;
  s = s.replace(/\bCONSELHO REGIONAL DE MEDICINA\b/g, ' CRM ').replace(/\bSOB O\b/g, ' ');
  // O RQE é da especialidade, e tem o lugar dele.
  s = s.replace(/\bRQES?\b[^0-9A-Z]*(?:N[O.]?[^0-9A-Z]*)?[\d.-]+(?:\s*(?:[,;/]|E\b)\s*[\d.-]+(?![\d.]*[\s/-]*[A-Z]{2}\b))*/g, ' ');
  for (const [uf, nome] of Object.entries(ESTADOS).sort((a, b) => b[1].length - a[1].length)) s = s.replace(new RegExp(`\\b${nome}\\b`, 'g'), ` ${uf} `);
  for (const [nome, uf] of Object.entries(REGIONAIS)) s = s.replace(new RegExp(`\\b${nome}(?![A-Z])`, 'g'), ` CRM ${uf} `);
  // "CRMSP", "SP123456" e "123456SP": o estado colado se solta.
  s = s.replace(/\b(CRM|CRO|CRP|CRN|CRF|COREN)([A-Z]{2})(?![A-Z])/g, (x, c: string, uf: string) => (uf in ESTADOS ? ` ${c} ${uf} ` : x));
  // "CRM-PE-21345" e "N21345": o traço e o N da frente não são do número.
  s = s.replace(/\b(CRM|CRMV|CRO|[A-Z]{2})[\s./-]+(?=\d)/g, '$1 ').replace(/\bN[.\s]*(?=\d)/g, ' ');
  s = s.replace(/\b([A-Z]{2,7})(?=\d)/g, '$1 ').replace(/(\d)[\s./-]*([A-Z]{2})(?![A-Z])/g, (x, n: string, uf: string) => (uf in ESTADOS ? `${n} ${uf} ` : x));
  s = s.replace(/(\d-?[A-Z])[\s./-]+([A-Z]{2})(?![A-Z])/g, (x, n: string, uf: string) => (uf in ESTADOS ? `${n} ${uf} ` : x));
  // A região faz parte do número: CREFITO-3 12345-F.
  s = s.replace(/\b(CREFITO|CREFONO|CRP|CRN|CRBM|CRTR)[\s-]*(\d{1,2})[\s/-]+(?=\d)/g, (_, c: string, r: string) => ` ${c} ${r}${c === 'CRP' ? '/' : '-'}`);
  const tem = (l: readonly string[]): string[] => [...new Set((s.match(/[A-Z]+/g) ?? []).filter((p) => l.includes(p)))];
  const conselhos = tem(CONSELHOS), ufs = tem(Object.keys(ESTADOS));
  const partes = s.trim().split(/[\s,;:()]+|(?<![\dA-Z])[./-]+|[./-]+(?![\dA-Z])/).filter(Boolean);
  const numeros: string[] = [];
  let antes = '', fim = -2, estranha = false;
  partes.forEach((p, i) => {
    if (/\d/.test(p)) {
      // "98 765" é um número só, e no Rio o 52 vem solto na frente. Fora disso, dois números são dois.
      const a = fim === i - 1 ? numeros.at(-1)! : '';
      if (/^\d{1,3}$/.test(a) && /^\d{3}$/.test(p)) numeros[numeros.length - 1] = a + p;
      else if (a === '52' && ufs.includes('RJ') && /^\d{2,4}\.?\d{3}-?\d?$/.test(p)) numeros[numeros.length - 1] = `52-${p}`;
      else numeros.push(p);
      fim = i;
    } else
      for (const l of p.split(/[./-]+/).filter(Boolean)) {
        if (fim === i - 1 && (/^[A-Z]$/.test(l) && l !== 'E' || CATEGORIAS.includes(l))) numeros[numeros.length - 1] += `-${l}`;
        else if (CATEGORIAS.includes(l)) antes = l;
        else if (!CONSELHOS.includes(l) && !(l in ESTADOS) && !SOBRA.includes(l)) estranha = true;
      }
  });
  const conselho = conselhos[0] ?? casa;
  if (conselhos.length > 1 || ufs.length > 1 || numeros.length > 1) return nada('Escreva um registro só: o conselho, o número e o estado.');
  if (!numeros.length) return nada('Falta o número do registro.');
  if (!conselho) return nada('Falta o conselho, como CRM.');
  if (!ufs.length) return nada('Falta o estado do registro, como SP.');
  const numero = (antes ? `${antes}-` : '') + numeros[0]!, uf = ufs[0]!;
  if (conselho === 'CRM' && uf === 'RJ' && numero.replace(/\D/g, '').length < 4) return nada('No Rio, o número vem depois do 52. Escreva inteiro, como 52-12345-6.');
  if (letraNoLugar(numero)) return nada('Há uma letra no meio do número. Se for zero, escreva 0.');
  if (estranha || !registroCerto(conselho, numero, uf)) return nada('Não entendi este registro. Escreva só o conselho, o número e o estado.');
  return { conselho, numero, uf };
}
