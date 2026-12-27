import { reais } from '../nucleo/dinheiro';
import { dizUso } from '../ia/ajuda';
import { diaCheio, horaDe, partes } from '../nucleo/tempo';
import type { AjudaIa } from '../nucleo/tipos';

/** O que `POST /pacientes/{id}/levar` devolve: as linhas da pessoa, tabela por tabela. */
export interface Tudo { clinica: string; aviso: string; /** Só o prontuário da profissão de quem pediu saiu. */ aviso_da_profissao?: string; dados: Record<string, Record<string, unknown>[]> }

/** Na ordem em que alguém lê. Tabela que não está aqui entra no fim, com o próprio nome. */
const TABELAS: Record<string, string> = {
  pacientes: 'Cadastro', pacientes_ficha: 'Endereço e contatos', alergias: 'Alergias', atendimentos: 'Consultas', adendos: 'Complementos do atendimento', receitas: 'Receitas', exames: 'Exames', exame_itens: 'Resultados de exame', documentos: 'Documentos', anexos: 'Arquivos', papeis: 'Papéis assinados', infusoes: 'Infusões', checagens: 'Checagens de infusão', arcadas: 'Arcada dentária', preconsultas: 'Respostas de antes do atendimento', compromissos: 'Horários', autorizacoes: 'Autorizações do convênio', consentimentos: 'O que autorizou', orcamentos: 'Orçamentos', orcamento_itens: 'Itens de orçamento', lancamentos: 'Pagamentos', mensagens: 'Mensagens', avisos_paciente: 'Avisos', opinioes: 'Opiniões', espera: 'Lista de espera',
};
const CAMPOS: Record<string, string> = {
  ajuda_ia: 'Ajuda de inteligência artificial', ajuda_ia_contada_em: 'Ajuda da inteligência artificial contada em',
  cpf: 'CPF', nome: 'Nome', nome_social: 'Nome social', email: 'E-mail', telefone: 'Telefone', nascimento: 'Nascimento', convenio: 'Convênio', convenio_validade: 'Validade do convênio', criado_em: 'Criado em', criada_em: 'Criada em', cep: 'CEP', uf: 'Estado', ibge: 'Código da cidade', rua: 'Rua', numero: 'Número', mae: 'Mãe', observacao: 'Observação', substancia: 'Substância', reacao: 'Reação', gravidade: 'Gravidade', comecou_em: 'Começou em', encerrado_em: 'Encerrado em', texto: 'Texto', situacao: 'Situação', titulo: 'Título', itens: 'Itens', inicio: 'Início', fim: 'Fim', instrucao: 'Como usar', se_precisar: 'Se precisar', continuo: 'Uso contínuo', vezes: 'Vezes por dia', dias: 'Dias', dose: 'Dose', unidade: 'Unidade', quantidade: 'Quantidade', assinada_em: 'Assinada em', emitido_em: 'Emitido em', valor: 'Valor', nota: 'Nota', complemento: 'Complemento', profissao: 'Profissão', conheceu: 'Como conheceu a clínica', emergencia_nome: 'Contato de emergência', emergencia_telefone: 'Telefone de emergência', registrada_em: 'Registrada em', feito_em: 'Feito em', laboratorio: 'Laboratório', descricao: 'Descrição', chegou_em: 'Chegou em', terminou_em: 'Terminou em',
};
/** O que só serve ao sistema por dentro. */
const some = (k: string): boolean => k === 'id' || k === 'versao' || k === 'base' || k === 'quando' || k.endsWith('_id') || k.endsWith('_por');
const DINHEIRO = /^(valor|total|desconto|entrada|a_pagar|pago|preco)(_|$)/;

export const seguro = (t: string): string => t.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const palavra = (k: string): string => CAMPOS[k] ?? (k[0]!.toUpperCase() + k.slice(1)).replaceAll('_', ' ');

function diz(k: string, v: unknown, fuso: string): string {
  if (typeof v === 'boolean') return v ? 'Sim' : 'Não';
  if (typeof v === 'number') return DINHEIRO.test(k) ? seguro(reais(v)) : String(v).replace('.', ',');
  if (typeof v === 'string') {
    if (/^\d{4}-\d\d-\d\d$/.test(v)) return diaCheio(v);
    if (/^\d{4}-\d\d-\d\dT/.test(v)) return `${diaCheio(partes(v, fuso).dia)}, ${horaDe(v, fuso)}`;
    return seguro(v).replaceAll('\n', '<br>');
  }
  if (Array.isArray(v)) return v.length ? `<ul>${v.map((x) => `<li>${diz(k, x, fuso)}</li>`).join('')}</ul>` : '';
  if (k === 'ajuda_ia' && v) return seguro(`${dizUso(v as AjudaIa)}. Quem atendeu conferiu em ${diaCheio(partes((v as AjudaIa).em, fuso).dia)}, ${horaDe((v as AjudaIa).em, fuso)}`);
  if (v && typeof v === 'object') return campos(v as Record<string, unknown>, fuso);
  return '';
}
function campos(o: Record<string, unknown>, fuso: string): string {
  const l = Object.entries(o).filter(([k]) => !some(k)).map(([k, v]) => [palavra(k), diz(k, v, fuso)] as const).filter(([, v]) => v);
  return l.length ? `<dl>${l.map(([k, v]) => `<dt>${seguro(k)}</dt><dd>${v}</dd>`).join('')}</dl>` : '';
}

/** Uma página que a pessoa abre em qualquer aparelho e imprime. Tudo que veio de fora entra escapado. */
export function pagina(t: Tudo, nome: string, fuso: string, agora: number): string {
  const ordem = [...Object.keys(TABELAS).filter((k) => k in t.dados), ...Object.keys(t.dados).filter((k) => !(k in TABELAS))];
  const partes_ = ordem.map((k) => {
    const itens = t.dados[k]!.map((o) => campos(o, fuso)).filter(Boolean);
    return itens.length ? `<section><h2>${seguro(TABELAS[k] ?? palavra(k))}</h2>${itens.map((x) => `<article>${x}</article>`).join('')}</section>` : '';
  });
  const quando = new Date(agora).toISOString();
  return `<!doctype html><html lang="pt-BR"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Ficha de ${seguro(nome)}</title><style>body{max-width:760px;margin:0 auto;padding:32px 20px 60px;font:15px/1.5 system-ui,sans-serif;color:#17181a}h1{margin:0;font-size:24px}h2{margin:32px 0 8px;padding-bottom:6px;border-bottom:2px solid #f9b52b;font-size:17px}article{padding:12px 0;border-bottom:1px solid #ececea;break-inside:avoid}dl{display:grid;grid-template-columns:170px 1fr;gap:4px 16px;margin:0}dt{color:#54565a}dd{margin:0;overflow-wrap:anywhere}ul{margin:0;padding-left:18px}dd dl{grid-template-columns:120px 1fr}p{color:#54565a}@media(max-width:560px){dl,dd dl{grid-template-columns:1fr;gap:0}dd{margin-bottom:6px}}</style><h1>${seguro(nome)}</h1><p>${seguro(t.clinica)}. Tirado em ${diaCheio(partes(quando, fuso).dia)}, às ${horaDe(quando, fuso)}.<br>${seguro([t.aviso_da_profissao, t.aviso].filter(Boolean).join(' '))}</p>${partes_.join('')}</html>`;
}
