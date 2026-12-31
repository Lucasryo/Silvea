/** O texto de um documento: pedaços fixos e campos entre colchetes. */
import { pal } from '../areas/palavras.svelte';
import { lista, plural, semAcento } from '../nucleo/texto';
import type { AreaId } from '../areas/tipos';
import type { DocumentoCurto, ModeloDocumento, QuemAssina, SituacaoDocumento } from '../nucleo/tipos';

export type Pedaco = { t: string } | { campo: string };
export function pedacos(texto: string): Pedaco[] {
  return texto
    .split(/(\[[^\]\n]+\])/)
    .filter(Boolean)
    .map((x) => (/^\[[^\]\n]+\]$/.test(x) ? { campo: x.slice(1, -1) } : { t: x }));
}
/** `[Hora de saída]` e `hora de saida` são o mesmo campo, aqui e no servidor. */
export const chave = (nome: string): string => semAcento(nome.trim()).replace(/\s+/g, ' ');
/** O servidor põe nome, data e quem assina: ninguém troca. As horas e a ficha do animal ele sugere. */
const FIXOS = ['nome do paciente', 'nome social', 'nascimento', 'cpf', 'data', 'profissional', 'registro', 'clinica', 'nome do animal', 'nome do tutor', 'cpf do tutor'];
const HORAS = ['hora de chegada', 'hora de saida'];
const DA_FICHA = ['endereco do paciente', 'especie', 'raca', 'sexo do animal', 'idade do animal', 'pelagem', 'microchip', 'peso do animal', 'endereco do tutor', 'telefone do tutor', 'dia do obito'];
export const fixo = (nome: string): boolean => FIXOS.includes(chave(nome));
/** Do cadastro, mas a pessoa pode dizer na hora: sem o CPF na ficha, o documento não pode ficar preso. */
export const naHora = (nome: string): boolean => ['nascimento', 'cpf', 'cpf do tutor'].includes(chave(nome));
/** A lacuna de hora aceita a hora de agora com um toque. */
export const ehHora = (nome: string): boolean => HORAS.includes(chave(nome));
export const sozinho = (nome: string): boolean => fixo(nome) || ehHora(nome) || DA_FICHA.includes(chave(nome));
const DE_TODOS = ['data', 'hora de chegada', 'hora de saída', 'profissional', 'registro', 'clínica'];
export const SOZINHOS = ['nome do paciente', 'nome social', 'nascimento', 'CPF', 'endereço do paciente', ...DE_TODOS];
export const DO_ANIMAL = ['nome do animal', 'espécie', 'raça', 'sexo do animal', 'idade do animal', 'pelagem', 'microchip', 'peso do animal', 'nome do tutor', 'CPF do tutor', 'endereço do tutor', 'telefone do tutor', ...DE_TODOS];

const literal = (t: string): string => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
/** O que o servidor pôs em cada campo, lido do texto pronto. Campo sem resposta não entra. */
export function valores(base: string, texto: string): Record<string, string> {
  const p = pedacos(base);
  const m = new RegExp(`^${p.map((x) => ('campo' in x ? '([\\s\\S]*?)' : literal(x.t))).join('')}$`).exec(texto);
  const r: Record<string, string> = {};
  let i = 0;
  for (const x of p) {
    if (!('campo' in x)) continue;
    const v = m?.[++i];
    if (v && v !== `[${x.campo}]`) r[chave(x.campo)] = v;
  }
  return r;
}
const EXEMPLO: Record<string, string> = { 'dias de afastamento': '1 dia', exames: 'hemograma completo', motivo: 'acompanhamento', resumo: 'em uma ou duas frases', validade: '30 dias', 'hora de chegada': '08:00', 'hora de saida': '09:00' };


/** Respostas de um toque para o que mais se pergunta. As marcadas com `varias` somam. */
const RESPOSTAS: Record<string, { v: string[]; varias?: true }> = {
  'dias de afastamento': { v: ['1 dia', '2 dias', '3 dias', '7 dias'] },
  exames: { v: ['hemograma completo', 'glicemia em jejum', 'colesterol total e frações', 'TSH', 'urina tipo 1'], varias: true },
  motivo: { v: ['acompanhamento', 'exame de rotina', 'antes de um procedimento'] },
  validade: { v: ['30 dias', '60 dias', '90 dias'] },
  especialidade: { v: ['fisioterapia', 'nutrição', 'psicologia', 'cardiologia'] },
};
/** O que muda de uma profissão para outra. O resto é o de cima. */
const DA_AREA: Partial<Record<AreaId, Record<string, string[]>>> = {
  nutricao: { exames: ['hemograma completo', 'glicemia em jejum', 'hemoglobina glicada', 'colesterol total e frações', 'ferritina', 'vitamina D', 'vitamina B12'], motivo: ['avaliação nutricional', 'acompanhamento'], especialidade: ['endocrinologia', 'gastroenterologia', 'psicologia', 'educação física'] },
  veterinaria: { exames: ['hemograma completo', 'função renal e hepática', 'exame de urina', 'exame de fezes', 'ultrassom abdominal', 'raio X'], motivo: ['acompanhamento', 'exame de rotina', 'antes de uma cirurgia'], especialidade: ['cardiologia', 'dermatologia', 'oftalmologia', 'ortopedia'], imunizacoes: ['em dia, conforme a carteira'], 'notificacao obrigatoria': ['não se aplica'] },
  psicologia: { especialidade: ['psiquiatria', 'neurologia', 'neuropsicologia', 'clínica médica'], 'quem pediu': ['a própria pessoa', 'a escola', 'o médico que acompanha'], frequencia: ['uma vez por semana', 'a cada quinze dias'], 'tempo de sessao': ['50 minutos', '60 minutos'], 'presencial ou pela internet': ['presencial', 'pela internet'] },
  fisioterapia: { especialidade: ['ortopedia', 'neurologia', 'reumatologia', 'educação física'], frequencia: ['duas vezes por semana', 'três vezes por semana'] },
  fono: { especialidade: ['otorrinolaringologia', 'neurologia', 'odontologia', 'psicologia'], frequencia: ['uma vez por semana', 'duas vezes por semana'] },
  terapia_ocupacional: { especialidade: ['neurologia', 'fisioterapia', 'fonoaudiologia', 'psicologia'], frequencia: ['uma vez por semana', 'duas vezes por semana'] },
  estetica: { especialidade: ['dermatologia', 'endocrinologia', 'nutrição'] },
  podologia: { especialidade: ['angiologia', 'ortopedia', 'endocrinologia', 'dermatologia'], prioridade: ['imediata', 'nesta semana'], 'direito, esquerdo ou os dois': ['direito', 'esquerdo', 'os dois'] },
};
/** O que se faz em cada profissão, para o exemplo dentro da lacuna. */
const FAZ: Record<AreaId, string> = {
  medica: 'retirada de pontos', odonto: 'extração do siso', nutricao: 'avaliação física', veterinaria: 'limpeza dos dentes', psicologia: 'entrevista e observação', fisioterapia: 'terapia manual',
  fono: 'avaliação da deglutição', terapia_ocupacional: 'treino das atividades do dia', estetica: 'limpeza de pele', podologia: 'corte das unhas e retirada do calo',
};
/** O exemplo na lacuna é da profissão de quem escreve: sem um que sirva, o nome do campo. */
export function exemplo(campo: string, area: AreaId = 'medica'): string {
  const c = chave(campo);
  return c === 'procedimento' ? FAZ[area] : (DA_AREA[area]?.[c]?.[0] ?? EXEMPLO[c] ?? RESPOSTAS[c]?.v[0] ?? campo);
}
/** A profissão da folha: a única que a usa, ou a de quem está na tela. */
export const areaDaFolha = (m: Pick<ModeloDocumento, 'areas'> | undefined, minhas: AreaId[]): AreaId | undefined => (m?.areas.length === 1 ? (m.areas[0] as AreaId) : minhas[0]);
/** O que ainda dá para responder com um toque, dado o que já está escrito. */
export function sugere(campo: string, valor: string, area?: AreaId): string[] {
  const dela = area && DA_AREA[area]?.[chave(campo)];
  const r = dela ? { v: dela, varias: RESPOSTAS[chave(campo)]?.varias } : RESPOSTAS[chave(campo)];
  if (!r || (valor && !r.varias)) return [];
  const tem = valor.split(',').map((x) => semAcento(x.trim()));
  return r.v.filter((x) => !tem.includes(semAcento(x)));
}
export const junta = (campo: string, valor: string, x: string): string => (valor && RESPOSTAS[chave(campo)]?.varias ? `${valor.replace(/[,\s]+$/, '')}, ${x}` : x);

/** Papel que fala de um dia não se repete: o atestado e a declaração são de hoje, e quem assina responde por hoje. */
const DO_DIA = ['atestado', 'declaracao'];
/** O papel igual que a pessoa já levou, para oferecer as mesmas respostas. A lista vem do mais novo. */
export const oUltimo = <T extends Pick<DocumentoCurto, 'id' | 'tipo' | 'titulo' | 'situacao'>>(l: T[], d: Pick<DocumentoCurto, 'id' | 'tipo' | 'titulo'>): T | undefined =>
  DO_DIA.includes(d.tipo) ? undefined : l.find((x) => x.id !== d.id && x.tipo === d.tipo && x.titulo === d.titulo && x.situacao !== 'rascunho' && x.situacao !== 'cancelado');
/** As respostas dele que servem nas lacunas em branco. Hora e o que vem do cadastro são de cada papel. */
export const asMesmas = (faltam: string[], campos: Record<string, string>): [string, string][] =>
  faltam.flatMap((n) => { const v = campos[chave(n)]?.trim(); return v && !fixo(n) && !ehHora(n) ? [[n, v] as [string, string]] : []; });

export const ASSINA: Record<QuemAssina, string> = { profissional: 'Profissional', recepcao: 'Recepção', get paciente() { return pal.Dono; }, get os_dois() { return `Profissional e ${pal.dono}`; } };
export const clinico = (m: Pick<ModeloDocumento, 'assina' | 'tipo'>): boolean => m.assina === 'profissional' || m.assina === 'os_dois' || ['atestado', 'exame', 'encaminhamento'].includes(m.tipo);

/** O que se diz do modelo na lista: quanto ele pergunta e se o texto ainda pede leitura. */
export const pedeQuanto = (m: Pick<ModeloDocumento, 'perguntas' | 'conferir'>): string => `${m.perguntas.length ? `Pergunta ${plural(m.perguntas.length, 'coisa', 'coisas')}` : 'Preenche sozinho'}${m.conferir ? '. Texto a conferir' : ''}`;
export interface Grupo { nome: string; itens: ModeloDocumento[] }
/**
 * Os da profissão primeiro, e depois os que servem a mais gente. O que a clínica médica também usa é comum: atestado,
 * encaminhamento. Numa casa de várias áreas, cada grupo tem o nome de quem usa. Um grupo só não tem nome.
 */
export function grupos(l: ModeloDocumento[], areas: AreaId[], nomes: Record<AreaId, { nome: string }>): Grupo[] {
  const varias = areas.length > 1;
  // Modelo sem área é o que a clínica criou para todos.
  const comum = (m: ModeloDocumento): boolean => (varias ? !m.areas.length || areas.every((a) => m.areas.includes(a)) : areas[0] === 'medica' || m.areas.includes('medica'));
  const g = new Map<string, Grupo>();
  const poe = (nome: string, m: ModeloDocumento): void => void (g.get(nome) ?? g.set(nome, { nome, itens: [] }).get(nome)!).itens.push(m);
  for (const a of areas) for (const m of l) if (!comum(m) && (varias ? areas.find((x) => m.areas.includes(x)) === a : true)) poe(lista((varias ? areas.filter((x) => m.areas.includes(x)) : areas).map((x, i) => (i ? nomes[x].nome.toLowerCase() : nomes[x].nome))), m);
  for (const m of l) if (comum(m)) poe(varias ? 'De todas as áreas' : 'Outros', m);
  const r = [...g.values()];
  return r.length > 1 || varias ? r : r.map((x) => ({ ...x, nome: '' }));
}

/** A situação em uma etiqueta: nunca só a cor. */
export function situacao(d: Pick<DocumentoCurto, 'situacao' | 'visto_em' | 'paciente_assinou_em'>, hora: (q: string) => string): { t: string; tom: '' | 'feito' | 'atencao' | 'critico' } {
  const S: Record<SituacaoDocumento, ReturnType<typeof situacao>> = {
    rascunho: { t: 'Rascunho', tom: '' },
    aguarda_paciente: { t: d.visto_em ? `Lido às ${hora(d.visto_em)}` : `Espera o ${pal.dono}`, tom: 'atencao' },
    emitido: d.visto_em ? { t: `Visto às ${hora(d.visto_em)}`, tom: '' } : { t: 'Emitido', tom: 'feito' },
    assinado: { t: d.paciente_assinou_em ? `Assinado às ${hora(d.paciente_assinou_em)}` : 'Assinado', tom: 'feito' },
    cancelado: { t: 'Cancelado', tom: 'critico' },
  };
  return S[d.situacao];
}
/** A miniatura do modelo: cada palavra vira um traço. Cor da clínica é o que se preenche sozinho, atenção é o que pergunta. */
export function tracos(texto: string, linhas = 5, largura = 100): { w: number; tom: '' | 'cor' | 'ambar' }[][] {
  const r: { w: number; tom: '' | 'cor' | 'ambar' }[][] = [[]];
  let x = 0;
  const poe = (n: number, tom: '' | 'cor' | 'ambar'): void => {
    const w = Math.max(6, Math.min(38, n * 2.3));
    if (x + w > largura) {
      r.push([]);
      x = 0;
    }
    r[r.length - 1]!.push({ w, tom });
    x += w + 4;
  };
  for (const p of pedacos(texto)) {
    if ('campo' in p) poe(p.campo.length, sozinho(p.campo) ? 'cor' : 'ambar');
    else
      p.t.split(/(\n+)/).forEach((b) => {
        if (b.startsWith('\n')) {
          for (let i = 0; i < b.length; i++) r.push([]);
          x = 0;
        } else for (const w of b.match(/\S+(\s\S+)?/g) ?? []) if (/[\p{L}\d]/u.test(w)) poe(w.length, '');
      });
  }
  return r.slice(0, linhas);
}
