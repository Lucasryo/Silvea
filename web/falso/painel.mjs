// O painel da Silvea no servidor de mentira: só o bastante para as telas de cobrança. Clínicas e valores inventados.
// Entra direto, sem senha. O papel de quem entrou muda com PUT /falso {"papel": "leitura"}.
import { randomUUID } from 'node:crypto';
const dia = (iso, n) => new Date(Date.parse(`${iso}T12:00:00Z`) + n * 864e5).toISOString().slice(0, 10);
const PRECO = { essencial: 11100, clinica: 22200, rede: 33300 };
const PLANOS = [['essencial', 'Essencial', 1], ['clinica', 'Clínica', 3], ['rede', 'Rede', 10]].map(([id, nome, usuarios_ate]) => ({ id, nome, preco: PRECO[id], usuarios_ate, pessoa_a_mais: { essencial: null, clinica: 4400, rede: 5500 }[id], fora: [], versao: 1 }));
const CASAS = [['Lumiar', 'clinica'], ['Aroeira Odontologia', 'essencial'], ['Quintal Veterinária', 'clinica'], ['Horta Nutrição', 'essencial'], ['Ipê Psicologia', 'essencial'], ['Vértice Reabilitação', 'rede'], ['Alva Estética', 'clinica'], ['Pequi Pediatria', 'clinica']].map(([nome, plano]) => ({ id: randomUUID(), nome, plano }));
let itens = null, provedor = { id: 'cobranca', ligado: true, final: '9Z9Z', teste: true, avisos_em: 'http://abrir.localhost:8291/chega/cobranca/stripe', endereco: null, mudou_em: null, versao: 1, usado_em: null, ultimo_erro: null };
function semeia(h) {
  const um = (n, x) => ({ clinica: CASAS[n].id, nome: CASAS[n].nome, situacao: 'ativa', plano: PLANOS.find((p) => p.id === CASAS[n].plano).nome, valor: PRECO[CASAS[n].plano], valor_contrato: PRECO[CASAS[n].plano], como: 'cartao', final: '4242', cobra_em: null, pago_ate: null, cancela_em: null, atrasada_desde: null, dias_atraso: 0, pode_leitura: false, leitura_em: null, so_leitura: false, a_mais: 0, troca: null, falhas: 0, visto_em: new Date().toISOString(), versao: 1, ...x });
  const tarde = (n) => ({ situacao: 'atrasada', pago_ate: dia(h, -n), atrasada_desde: dia(h, -n), dias_atraso: n, pode_leitura: n >= 7 });
  return [um(7, tarde(9)), um(2, { ...tarde(11), leitura_em: `${dia(h, 1)}T06:00:00Z` }), um(4, { ...tarde(3), falhas: 2 }), um(3, { situacao: 'cancelada', atrasada_desde: dia(h, -4), dias_atraso: 4, pago_ate: dia(h, -4) }), um(5, { a_mais: 2, valor: 44300, valor_contrato: 44300, troca: { plano: 'Clínica', a_mais: 1, valor: 26600, em: dia(h, 9) }, cobra_em: dia(h, 9), pago_ate: dia(h, 9) }), um(6, { cancela_em: dia(h, 12), pago_ate: dia(h, 12) }), um(1, { situacao: 'marcada', cobra_em: dia(h, 6) }), um(0, { cobra_em: dia(h, 20), pago_ate: dia(h, 20) })];
}
/** Devolve `[status, corpo]`. */
export function painel(metodo, rota, q, b, papel, h, Erro) {
  itens ??= semeia(h);
  const cobra = () => { if (!['dono', 'financeiro'].includes(papel)) throw new Erro(403, 'sem_acesso', 'Seu papel não inclui esta ação.'); };
  const r = `${metodo} ${rota.slice(11)}`;
  if (r === 'GET /eu') return [200, { id: CASAS[0].id, nome: 'Equipe de exemplo', email: 'equipe@silvea.exemplo', papel }];
  if (r === 'GET /planos') return [200, { itens: PLANOS }];
  if (r === 'GET /clinicas') return [200, { itens: CASAS.map((c, n) => { const p = PLANOS.find((x) => x.id === c.plano), a_mais = n === 5 ? 2 : n === 2 ? 1 : 0; return { id: c.id, nome: c.nome, slug: `casa${n}`, endereco: `casa${n}.localhost`, area: null, areas: { ids: ['medica'], jeito: 'equipe', versao: 1 }, situacao: 'ativa', passo: 5, aviso: null, plano: { id: p.id, nome: p.nome }, desconto: null, responsavel: 'Responsável de exemplo', desde: dia(h, -90), usuarios: p.usuarios_ate + a_mais - (n % 2), a_mais, a_mais_valor: a_mais * (p.pessoa_a_mais ?? 0), modulos: [], usada_em: new Date().toISOString(), versao: 1, valor: null, dia_vence: 10, telefone: null, email: null, pedidos: [], experimenta: [], uso: Array(14).fill(1) }; }), cursor: null }];
  if (r === 'GET /recursos') return [200, { itens: [] }];
  const pl = /^PUT \/planos\/([\w-]+)$/.exec(r);
  if (pl) {
    cobra();
    const i = PLANOS.findIndex((p) => p.id === pl[1]);
    if (!('pessoa_a_mais' in b)) throw new Erro(422, 'falta_pessoa_a_mais', 'Faltou dizer o preço da pessoa a mais.');
    const p = { id: pl[1], nome: b.nome, preco: b.preco, usuarios_ate: b.usuarios_ate, pessoa_a_mais: b.pessoa_a_mais, fora: b.fora, versao: b.versao + 1 };
    if (i < 0) PLANOS.push(p); else PLANOS[i] = p;
    return [200, p];
  }
  if (r === 'GET /assinaturas') return [200, { ligada: provedor.ligado, dias_para_leitura: 7, itens }];
  if (r === 'GET /provedores/email') return [200, { id: 'email', ligado: false, final: null, remetente: null, servidor: null, porta: null, usuario: null, mudou_em: null, versao: 1, usado_em: null, ultimo_erro: null, esperando: 0 }];
  if (r === 'GET /provedores/cobranca') return [200, provedor];
  if (r === 'PUT /provedores/cobranca') {
    if (papel !== 'dono') throw new Erro(403, 'sem_acesso', 'Seu papel não inclui esta ação.');
    if (!b.ligado && itens.some((a) => ['marcada', 'ativa', 'atrasada'].includes(a.situacao))) throw new Erro(409, 'tem_assinatura', 'Há clínica assinando. Pare de cobrar cada uma antes de desligar.');
    provedor = { ...provedor, ligado: b.ligado, final: b.chave ? b.chave.slice(-4) : provedor.final, endereco: b.endereco ?? provedor.endereco, mudou_em: new Date().toISOString(), versao: provedor.versao + 1 };
    return [200, provedor];
  }
  if (r === 'POST /provedores/cobranca/provar') return provedor.usado_em = new Date().toISOString(), [200, { chegou: true, erro: null }];
  if (r === 'GET /cobranca') {
    const mes = `${(q.get('mes') ?? h.slice(0, 7))}-01`;
    return [200, { mes, hoje: h, meses: [-2, -1, 0].map((n) => ({ mes: `${dia(mes, n * 30 + 2).slice(0, 7)}-01`, recebido: 111100 + n * 11100 })), itens: CASAS.map((c, n) => ({ id: c.id, nome: c.nome, responsavel: 'Responsável de exemplo', telefone: null, email: null, contrato: 'ativa', plano: PLANOS.find((p) => p.id === c.plano).nome, valor: PRECO[c.plano], combinado: false, vence: `${mes.slice(0, 7)}-10`, situacao: n % 3 ? 'aberta' : 'paga', em: n % 3 ? null : `${mes.slice(0, 7)}-09`, como: n % 3 ? null : n ? 'Cartão' : 'Pix', versao: 1, sozinha: n > 1 })) }];
  }
  const m = /^POST \/clinicas\/([\w-]+)\/assinatura$/.exec(r);
  if (m) {
    cobra();
    const a = itens.find((x) => x.clinica === m[1]);
    if (!a) throw new Erro(404, 'nao_encontrado', 'Isto não existe mais.');
    if (a.versao !== b.versao) throw new Erro(409, 'versao_antiga', 'Outra pessoa mudou isto agora. Confira antes de salvar.');
    if (b.faz === 'leitura' && !a.pode_leitura) throw new Erro(409, 'cedo_demais', 'Ainda é cedo: espere os sete dias.');
    const n = { ...a, versao: a.versao + 1, visto_em: new Date().toISOString(), falhas: 0, ...{ leitura: { leitura_em: `${dia(h, 1)}T06:00:00Z` }, desiste: { leitura_em: null }, valor: { valor: a.valor_contrato }, cancela: { situacao: 'cancelada', atrasada_desde: h, dias_atraso: 0, pode_leitura: false, leitura_em: null, cobra_em: null, cancela_em: null }, conferir: {} }[b.faz] };
    itens = itens.map((x) => (x === a ? n : x));
    return [200, n];
  }
  throw new Erro(404, 'nao_encontrado', 'Isto não existe no servidor de mentira.');
}
