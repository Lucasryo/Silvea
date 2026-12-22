/** O texto de um documento: pedaços fixos e campos entre colchetes. */
import { semAcento } from '../nucleo/texto';
import type { DocumentoCurto, ModeloDocumento, QuemAssina, SituacaoDocumento } from '../nucleo/tipos';
import type { NomeIcone } from '../pecas/icones';

export type Pedaco = { t: string } | { campo: string };
export function pedacos(texto: string): Pedaco[] {
  return texto
    .split(/(\[[^\]\n]+\])/)
    .filter(Boolean)
    .map((x) => (/^\[[^\]\n]+\]$/.test(x) ? { campo: x.slice(1, -1) } : { t: x }));
}
/** `[Hora de saída]` e `hora de saida` são o mesmo campo, aqui e no servidor. */
export const chave = (nome: string): string => semAcento(nome.trim()).replace(/\s+/g, ' ');
/** O servidor põe nome, data e quem assina: ninguém troca. As horas ele sugere. */
const FIXOS = ['nome do paciente', 'nome social', 'nascimento', 'cpf', 'data', 'profissional', 'registro', 'clinica'];
const HORAS = ['hora de chegada', 'hora de saida'];
export const fixo = (nome: string): boolean => FIXOS.includes(chave(nome));
export const sozinho = (nome: string): boolean => fixo(nome) || HORAS.includes(chave(nome));
export const SOZINHOS = ['nome do paciente', 'nome social', 'nascimento', 'CPF', 'data', 'hora de chegada', 'hora de saída', 'profissional', 'registro', 'clínica'];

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
const EXEMPLO: Record<string, string> = { 'dias de afastamento': '1 dia', exames: 'hemograma completo', motivo: 'acompanhamento', procedimento: 'retirada de pontos', especialidade: 'fisioterapia', resumo: 'em uma ou duas frases', validade: '30 dias', 'hora de chegada': '08:00', 'hora de saida': '09:00' };
export const exemplo = (campo: string): string => EXEMPLO[chave(campo)] ?? campo;

/** Respostas de um toque para o que mais se pergunta. As marcadas com `varias` somam. */
const RESPOSTAS: Record<string, { v: string[]; varias?: true }> = {
  'dias de afastamento': { v: ['1 dia', '2 dias', '3 dias', '7 dias'] },
  exames: { v: ['hemograma completo', 'glicemia em jejum', 'colesterol total e frações', 'TSH', 'urina tipo 1'], varias: true },
  motivo: { v: ['acompanhamento', 'exame de rotina', 'antes de um procedimento'] },
  validade: { v: ['30 dias', '60 dias', '90 dias'] },
  especialidade: { v: ['fisioterapia', 'nutrição', 'psicologia', 'cardiologia'] },
};
/** O que ainda dá para responder com um toque, dado o que já está escrito. */
export function sugere(campo: string, valor: string): string[] {
  const r = RESPOSTAS[chave(campo)];
  if (!r || (valor && !r.varias)) return [];
  const tem = valor.split(',').map((x) => semAcento(x.trim()));
  return r.v.filter((x) => !tem.includes(semAcento(x)));
}
export const junta = (campo: string, valor: string, x: string): string => (valor && RESPOSTAS[chave(campo)]?.varias ? `${valor.replace(/[,\s]+$/, '')}, ${x}` : x);

export const ASSINA: Record<QuemAssina, string> = { profissional: 'Profissional', recepcao: 'Recepção', paciente: 'Paciente', os_dois: 'Profissional e paciente' };
export const clinico = (m: Pick<ModeloDocumento, 'assina' | 'tipo'>): boolean => m.assina === 'profissional' || m.assina === 'os_dois' || ['atestado', 'exame', 'encaminhamento'].includes(m.tipo);

/** A situação em uma etiqueta: nunca só a cor. */
export function situacao(d: Pick<DocumentoCurto, 'situacao' | 'visto_em' | 'paciente_assinou_em'>, hora: (q: string) => string): { t: string; icone: NomeIcone; tom: '' | 'feito' | 'atencao' | 'critico' } {
  const S: Record<SituacaoDocumento, ReturnType<typeof situacao>> = {
    rascunho: { t: 'Rascunho', icone: 'nota', tom: '' },
    aguarda_paciente: { t: d.visto_em ? `Lido às ${hora(d.visto_em)}` : 'Espera o paciente', icone: d.visto_em ? 'olho' : 'relogio', tom: 'atencao' },
    emitido: d.visto_em ? { t: `Visto às ${hora(d.visto_em)}`, icone: 'olho', tom: '' } : { t: 'Emitido', icone: 'certo', tom: 'feito' },
    assinado: { t: d.paciente_assinou_em ? `Assinado às ${hora(d.paciente_assinou_em)}` : 'Assinado', icone: 'certo', tom: 'feito' },
    cancelado: { t: 'Cancelado', icone: 'x', tom: 'critico' },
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
