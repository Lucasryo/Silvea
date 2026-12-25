/**
 * O menu mostra poucos lugares, e cada um guarda as telas que são dele. O resto aparece ao parar o mouse no nome.
 * Tela nova entra em `MORA`: sem isso ela fica solta no menu, que é o que não queremos.
 */
export interface DoMenu { raiz: string; nome: string; secao?: 'Clínica' | 'Dinheiro' | 'Gestão' }
export interface Lugar<T extends DoMenu = DoMenu> {
  id: string;
  nome: string;
  /** A primeira é a que abre no clique. */
  telas: T[];
  /** As mesmas telas, em partes com título quando o lugar tem dois assuntos. */
  partes: { t: string; l: T[] }[];
  /** Vem depois do dia: dinheiro e gestão ficam um pouco afastados. */
  longe: boolean;
}

export const MORA: Record<string, string> = {
  hoje: 'hoje', agenda: 'agenda', interno: 'interno', atendimento: 'atendimento', pacientes: 'pacientes',
  // O que se usa com a pessoa na frente.
  receita: 'atendimento', prescricao: 'atendimento', arcada: 'atendimento', plano: 'atendimento', infusao: 'atendimento', internacao: 'atendimento', cirurgias: 'atendimento',
  // Listas de gente: quem chamar, quem está no meio de um tratamento.
  tutores: 'pacientes', tratamentos: 'pacientes', vacinas: 'pacientes', grupos: 'pacientes', empresas: 'pacientes', documentos: 'pacientes', contatos: 'pacientes',
  caixa: 'dinheiro', extrato: 'dinheiro', convenios: 'dinheiro', notas: 'dinheiro', repasses: 'dinheiro',
  orcamentos: 'dinheiro', pacotes: 'dinheiro', planos: 'dinheiro', servicos: 'dinheiro',
  direcao: 'gestao', relatorios: 'gestao', retorno: 'gestao', estoque: 'gestao', vigilancia: 'gestao', configuracoes: 'gestao',
};
const ORDEM = ['hoje', 'agenda', 'atendimento', 'pacientes', 'orcamentos', 'interno', 'dinheiro', 'gestao'];
const NOME: Record<string, string> = { dinheiro: 'Dinheiro', gestao: 'Gestão' };
const VENDE = ['orcamentos', 'pacotes', 'planos', 'servicos'];
const naOrdem = Object.keys(MORA);

export function lugaresDe<T extends DoMenu>(telas: T[]): Lugar<T>[] {
  const tem = new Set(telas.map((t) => t.raiz));
  const onde = (t: T): string => {
    // Na odonto e na estética o orçamento é do dia: tem lugar próprio.
    if (t.raiz === 'orcamentos' && t.secao === 'Clínica') return 'orcamentos';
    const m = MORA[t.raiz] ?? t.raiz;
    // Sem a tela que dá nome ao lugar, o que morava nela vai para a lista de gente, e na falta dela fica por si.
    if (m === 'atendimento' && !tem.has(m)) return tem.has('pacientes') ? 'pacientes' : t.raiz;
    return m === 'pacientes' && !tem.has(m) ? t.raiz : m;
  };
  const casas = new Map<string, T[]>();
  for (const t of telas) casas.set(onde(t), [...(casas.get(onde(t)) ?? []), t]);
  const vez = (id: string): number => (ORDEM.includes(id) ? ORDEM.indexOf(id) : ORDEM.indexOf('interno') - 0.5);
  return [...casas].sort(([a], [b]) => vez(a) - vez(b)).map(([id, l]) => {
    const dele = l.toSorted((a, b) => naOrdem.indexOf(a.raiz) - naOrdem.indexOf(b.raiz));
    const vende = id === 'dinheiro' ? dele.filter((t) => VENDE.includes(t.raiz)) : [];
    const resto = dele.filter((t) => !vende.includes(t));
    const nome = dele.length === 1 ? dele[0]!.nome : (NOME[id] ?? dele[0]!.nome);
    return { id, nome, telas: [...resto, ...vende], partes: vende.length && resto.length ? [{ t: 'O que entra e sai', l: resto }, { t: 'O que a clínica vende', l: vende }] : [{ t: '', l: dele }], longe: id === 'dinheiro' || id === 'gestao' };
  });
}

/** O que a pessoa quis deixar sempre à vista. Fica só neste aparelho, e só o endereço da tela. */
const chave = (eu: string): string => `silvea:menu:${eu}`;
export const CABEM = 4;
export function fixas(eu: string): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(chave(eu)) ?? '[]') as unknown;
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string').slice(0, CABEM) : [];
  } catch {
    return [];
  }
}
/** Fixa ou solta. Com o lugar cheio, sai a mais antiga: o menu não volta a crescer. */
export function troca(eu: string, raiz: string): string[] {
  const l = fixas(eu);
  const novo = l.includes(raiz) ? l.filter((x) => x !== raiz) : [...l, raiz].slice(-CABEM);
  try {
    localStorage.setItem(chave(eu), JSON.stringify(novo));
  } catch {
    /* navegador que não guarda: vale até fechar */
  }
  return novo;
}
