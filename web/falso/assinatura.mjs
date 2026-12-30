// A assinatura da Silvea no servidor de mentira. Os valores são inventados de propósito, todos com o mesmo algarismo: não são preço.
// Troque o estado com PUT /falso {"assinatura": "atrasada"}, ou comece com ASSINATURA=atrasada. Os nomes estão em ESTADOS.
// A página de pagamento também é de mentira, em /falso/pagina: dali se paga, o cartão é recusado, ou se volta sem pagar.
const dia = (iso, n) => new Date(Date.parse(`${iso}T12:00:00Z`) + n * 864e5).toISOString().slice(0, 10);
const madrugada = (d) => `${d}T06:00:00Z`;
const VALOR = { essencial: 11100, clinica: 22200, rede: 33300 };
const LEVA = { essencial: 1, clinica: 3, rede: 10 };
/** Por mês, cada pessoa a mais. O Essencial não vende. */
const PESSOA = { essencial: null, clinica: 4400, rede: 5500 };
const FORA = { essencial: ['repasses', 'rotinas', 'margem', 'previsao_caixa', 'api'], clinica: ['margem', 'api'], rede: [] };
const NOME = { essencial: 'Essencial', clinica: 'Clínica', rede: 'Rede' };
const TERMOS = { versao: '2026-12-30', partes: [['A mensalidade', 'Texto de exemplo do servidor de mentira. O verdadeiro mora no servidor.'], ['Cancelar', 'Cancelou, vale até o fim do que já foi pago.'], ['Atraso', 'Ninguém fica só para leitura sozinho: quem decide é uma pessoa.']] };
const fatura = (h, n, x = {}) => ({ id: `fatura-${n}`, valor: VALOR.clinica, situacao: 'paga', de: dia(h, -30 * n - 16), ate: dia(h, -30 * n + 14), paga_em: dia(h, -30 * n - 16), ver: `/falso/recibo?n=${n}`, ...x });
const assina = (x) => ({ situacao: 'ativa', plano: { id: 'clinica', nome: NOME.clinica }, valor: VALOR.clinica, como: 'cartao', final: '4242', cobra_em: null, pago_ate: null, cancela_em: null, atrasada_desde: null, leitura_em: null, versao: 1, ...x });

/** Cada estado diz só o que muda. `h` é o dia de hoje. */
export const ESTADOS = {
  desligada: () => ({ ligada: false, teste: null }),
  desligadafim: (h) => ({ ligada: false, teste: { ate: dia(h, 2), dias: 2 } }),
  teste: () => ({}),
  fim: (h) => ({ teste: { ate: dia(h, 2), dias: 2 }, comeca_em: dia(h, 3) }),
  acabou: (h) => ({ teste: { ate: dia(h, -3), dias: -3 }, comeca_em: null }),
  sem: () => ({ teste: null, comeca_em: null }),
  aberta: () => ({ abertas: true }),
  naocabe: () => ({ plano: { id: 'essencial', nome: NOME.essencial } }),
  recusada: (h) => ({ faturas: [fatura(h, 0, { situacao: 'aberta', paga_em: null, de: h, ate: dia(h, 30) })] }),
  marcada: (h) => ({ teste: null, assinatura: assina({ situacao: 'marcada', cobra_em: dia(h, 11) }) }),
  ativa: (h) => ({ teste: null, assinatura: assina({ cobra_em: dia(h, 14), pago_ate: dia(h, 14) }), faturas: [0, 1, 2].map((n) => fatura(h, n)) }),
  // Mudar o plano: a descida marcada, o cartão que não respondeu, o que recusa, e a conta que muda uma vez entre ler e confirmar.
  trocando: (h) => ESTADOS.ativa(h),
  mudando: (h) => ESTADOS.ativa(h),
  cartaoruim: (h) => ESTADOS.ativa(h),
  contavelha: (h) => ESTADOS.ativa(h),
  cancelando: (h) => ({ teste: null, assinatura: assina({ pago_ate: dia(h, 14), cancela_em: dia(h, 14) }), faturas: [fatura(h, 0)] }),
  atrasada: (h) => ({ teste: null, assinatura: assina({ situacao: 'atrasada', pago_ate: dia(h, -3), atrasada_desde: dia(h, -3) }), faturas: [fatura(h, 0, { situacao: 'perdida', paga_em: null, de: dia(h, -3), ate: dia(h, 27) }), fatura(h, 1)] }),
  marcaleitura: (h) => ({ teste: null, assinatura: assina({ situacao: 'atrasada', pago_ate: dia(h, -9), atrasada_desde: dia(h, -9), leitura_em: madrugada(dia(h, 1)) }), faturas: [fatura(h, 0, { situacao: 'perdida', paga_em: null }), fatura(h, 1)] }),
  leitura: (h) => ({ teste: null, so_leitura: true, assinatura: assina({ situacao: 'atrasada', pago_ate: dia(h, -12), atrasada_desde: dia(h, -12) }), faturas: [fatura(h, 0, { situacao: 'perdida', paga_em: null }), fatura(h, 1)] }),
  leiturateste: (h) => ({ teste: { ate: dia(h, -8), dias: -8 }, comeca_em: null, so_leitura: true }),
  parada: (h) => ({ teste: null, so_leitura: true, assinatura: assina({ cobra_em: dia(h, 14), pago_ate: dia(h, 14) }), faturas: [fatura(h, 0)] }),
  cancelada: (h) => ({ teste: null, comeca_em: null, assinatura: assina({ situacao: 'cancelada', pago_ate: dia(h, -4), atrasada_desde: dia(h, -4) }), faturas: [fatura(h, 1)] }),
};
let onde = ESTADOS[process.env.ASSINATURA] ? process.env.ASSINATURA : 'desligada';
const ASSINA = ['marcada', 'ativa', 'trocando', 'mudando', 'cartaoruim', 'contavelha'];
let plano = 'clinica';
/** Quantas pessoas a mais já se paga. Nulo é o bastante para a equipe caber. */
let mais = null;
let descida = null;
let leu = 0;
/** Pagou lá fora: o servidor só fica sabendo depois de algumas perguntas, como na vida. */
let chega = null;

export function troca(estado) {
  if (!ESTADOS[estado]) return false;
  [onde, chega, plano, mais, descida, leu] = [estado, null, 'clinica', null, null, 0];
  return true;
}
function conta(h, pessoas) {
  const v = { ligada: true, so_leitura: false, teste: { ate: dia(h, 10), dias: 10 }, plano: { id: 'clinica', nome: NOME.clinica }, pessoas, assinatura: null, comeca_em: dia(h, 11), abertas: false, faturas: [], termos: TERMOS, ...ESTADOS[onde](h) };
  const assina = ASSINA.includes(onde);
  if (assina && pessoas) mais ??= Math.max(0, pessoas - LEVA[plano]);
  const tem = assina ? (mais ?? 0) : 0;
  if (onde === 'trocando' && !descida) descida = { plano: 'rede', a_mais: 0 };
  if (assina) Object.assign(v, { plano: { id: plano, nome: NOME[plano] } }), Object.assign(v.assinatura, { plano: v.plano, valor: total(plano, tem) });
  const cabe = (id) => LEVA[id] + (id === v.plano.id ? tem : 0);
  return {
    ...v, muda: assina && onde !== 'mudando' && !descida, mudando: onde === 'mudando', a_mais: { tem, ate: LEVA[v.plano.id] },
    troca: descida && { plano: { id: descida.plano, nome: NOME[descida.plano] }, a_mais: descida.a_mais, valor: total(descida.plano, descida.a_mais), em: v.assinatura?.cobra_em ?? h, ate: LEVA[descida.plano] + descida.a_mais },
    planos: Object.keys(VALOR).map((id) => ({ id, nome: NOME[id], valor: total(id, id === v.plano.id ? tem : 0), so_plano: VALOR[id], pessoa: PESSOA[id], fora: FORA[id], ate: cabe(id), cabe: pessoas <= cabe(id) })),
  };
}
const total = (id, n) => VALOR[id] + n * (PESSOA[id] ?? 0);
/** A conta da troca. Metade do mês já passou, sempre. */
function daTroca(v, b, Erro, pessoas) {
  if (!v.assinatura) throw new Erro(409, 'sem_assinatura', 'A clínica ainda não assina.');
  if (v.mudando) throw new Erro(409, 'conferindo', 'Uma troca ainda espera a resposta do cartão. Tente de novo em alguns minutos.');
  if (v.troca) throw new Erro(409, 'ja_marcada', 'Já há uma troca marcada. Desista dela antes.');
  if (!v.muda) throw new Erro(409, v.assinatura.cancela_em ? 'vai_acabar' : 'atrasada', 'Agora não dá para mudar o plano.');
  if (!VALOR[b.plano]) throw new Erro(422, 'plano_desconhecido', 'Escolha um dos planos.');
  if (b.a_mais && !PESSOA[b.plano]) throw new Erro(422, 'sem_pessoa_a_mais', 'Este plano não vende pessoas a mais.');
  if (b.plano === plano && b.a_mais === mais) throw new Erro(422, 'nada_mudou', 'É o plano de hoje.');
  const ate = LEVA[b.plano] + b.a_mais;
  if (pessoas > ate) throw new Erro(409, 'plano_nao_cabe', 'A equipe não cabe neste plano.');
  const por_mes = total(b.plano, b.a_mais), dif = por_mes - v.assinatura.valor, gratis = v.assinatura.situacao === 'marcada';
  return { plano: { id: b.plano, nome: NOME[b.plano] }, a_mais: b.a_mais, ate, por_mes, cheio: por_mes, desconto_ate: null, agora: gratis || dif <= 0 ? 0 : Math.round(dif / 2) + (onde === 'contavelha' && leu ? 100 : 0), quando: gratis || dif > 0 ? null : v.assinatura.cobra_em, cobra_em: v.assinatura.cobra_em, em: 1 };
}
/** Cabe mais uma pessoa? Sem cobrança ligada, ninguém barra. */
export const cabeMaisUma = (h, n) => { const v = conta(h, n); return !v.assinatura || n < LEVA[v.plano.id] + v.a_mais.tem; };
/** O que o `/eu` ganha. Só para quem cuida do sistema. */
export function noEu(h) {
  const v = conta(h, 0), s = v.assinatura;
  return {
    suspensa: v.so_leitura,
    eu: { teste: v.teste && { ...v.teste, perto: v.teste.dias <= 3, avisada: false }, assinatura: s && { situacao: s.situacao, atrasada_desde: s.atrasada_desde, leitura_em: s.leitura_em, cancela_em: s.cancela_em } },
  };
}
export const rotas = (hoje, Erro, porta) => [
  ['GET', '/assinatura', 'ConfigurarModulos', ({ c }) => conta(hoje(), c.usuarios.length)],
  ['POST', '/assinatura/conferir', 'ConfigurarModulos', ({ c }) => {
    if (chega && --chega.faltam < 0) troca(chega.para);
    return conta(hoje(), c.usuarios.length); }],
  ['POST', '/assinatura/pagar', 'ConfigurarModulos', ({ c, b, de }) => {
    const v = conta(hoje(), c.usuarios.length);
    if (!v.ligada) throw new Erro(409, 'cobranca_desligada', 'A Silvea ainda não recebe por aqui. Fale com a gente.');
    if (v.faturas.some((f) => f.situacao === 'aberta') || (v.assinatura && v.assinatura.situacao !== 'cancelada')) throw new Erro(409, 'ja_assina', 'A clínica já assina.');
    const p = v.planos.find((x) => x.id === b.plano);
    if (!p) throw new Erro(422, 'plano_desconhecido', 'Escolha um dos planos.');
    if (!p.cabe) throw new Erro(409, 'plano_nao_cabe', 'A equipe não cabe neste plano.');
    if (b.termos !== TERMOS.versao) throw new Erro(409, 'termos_mudaram', 'Os termos mudaram. Leia de novo antes de continuar.');
    plano = b.plano;
    return { ir: `http://127.0.0.1:${porta}/falso/pagina?volta=${encodeURIComponent(de)}` }; }],
  ['POST', '/assinatura/portal', 'ConfigurarModulos', ({ c, de }) => {
    if (!conta(hoje(), c.usuarios.length).assinatura) throw new Erro(409, 'sem_assinatura', 'Ainda não há assinatura.');
    return { ir: `http://127.0.0.1:${porta}/falso/pagina?portal=1&volta=${encodeURIComponent(de)}` }; }],
  ['POST', '/assinatura/mudar/conta', 'ConfigurarModulos', ({ c, b }) => daTroca(conta(hoje(), c.usuarios.length), b, Erro, c.usuarios.length)],
  ['POST', '/assinatura/mudar', 'ConfigurarModulos', ({ c, b }) => {
    const n = c.usuarios.length, r = daTroca(conta(hoje(), n), b, Erro, n);
    if (b.termos !== TERMOS.versao) throw new Erro(409, 'termos_mudaram', 'Os termos mudaram. Leia de novo antes de continuar.');
    if (onde === 'contavelha' && !leu++) throw new Erro(409, 'conta_mudou', 'A conta mudou enquanto você olhava. Confira os valores de agora.');
    if (b.agora !== r.agora || b.por_mes !== r.por_mes) throw new Erro(409, 'conta_mudou', 'A conta mudou enquanto você olhava. Confira os valores de agora.');
    if (onde === 'cartaoruim' && r.agora) throw new Erro(409, 'cartao_recusou', 'O cartão não passou, e nada mudou. Troque o cartão ou tente de novo.');
    if (r.quando) descida = { plano: b.plano, a_mais: b.a_mais };
    else [plano, mais] = [b.plano, b.a_mais];
    return conta(hoje(), n); }],
  ['DELETE', '/assinatura/mudar', 'ConfigurarModulos', ({ c }) => {
    if (!descida) throw new Erro(409, 'nada_marcado', 'Não há troca marcada.');
    descida = null;
    if (onde === 'trocando') onde = 'ativa';
    return conta(hoje(), c.usuarios.length); }],
  ['POST', '/teste/visto', 'ConfigurarModulos', () => {}],
  ['GET', '/plano', 'ConfigurarModulos', ({ c }) => { const v = conta(hoje(), c.usuarios.length); return { plano: v.plano, limites: [
    { id: 'pessoas', nome: 'Pessoas que entram', usado: c.usuarios.length, teto: LEVA[v.plano.id] + v.a_mais.tem, passou: 'barra', renova_em: null }, { id: 'arquivos_mb', nome: 'Arquivos', usado: 9800, teto: 10240, passou: 'avisa', renova_em: null },
    { id: 'mensagens_mes', nome: 'Mensagens automáticas', usado: 120, teto: 1000, passou: 'avisa', renova_em: `${dia(`${hoje().slice(0, 7)}-28`, 5).slice(0, 7)}-01` }, { id: 'profissionais', nome: 'Quem atende', usado: 3, teto: null, passou: 'barra', renova_em: null },
  ] }; }],
];

/** As páginas de fora. Responde `true` quando o endereço era dela. */
export function pagina(url, res) {
  const volta = url.searchParams.get('volta') ?? '/';
  const html = (t) => res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }).end(`<!doctype html><meta name="viewport" content="width=device-width"><title>Página de mentira</title><body style="font:16px sans-serif;max-width:28rem;margin:3rem auto;padding:0 1rem"><h1>Página de pagamento de mentira</h1>${t}`);
  const link = (fez, t) => `<p><a href="/falso/pagou?fez=${fez}&volta=${encodeURIComponent(volta)}">${t}</a></p>`;
  if (url.pathname === '/falso/recibo') html('<p>Aqui sairia o recibo.</p>');
  else if (url.pathname === '/falso/pagina') {
    html(url.searchParams.has('portal') ? link('troca-ativa', 'Trocar o cartão') + link('troca-cancelando', 'Cancelar a assinatura') + link('troca-', 'Voltar')
      : link(`paga-${['teste', 'fim', 'aberta', 'naocabe'].includes(onde) ? 'marcada' : 'ativa'}`, 'Pagar no cartão') + link('paga-recusada', 'O cartão não passa') + link('paga-nada', 'Pagar, e a notícia nunca chega') + link('nao', 'Voltar sem pagar'));
  } else if (url.pathname === '/falso/pagou') {
    const [fez, para] = (url.searchParams.get('fez') ?? '').split('-');
    if (fez === 'paga') chega = ESTADOS[para] ? { para, faltam: 2 } : null;
    else if (fez === 'troca') troca(para);
    res.writeHead(302, { location: `${volta}/meu-plano${{ paga: '?pagou=sim', nao: '?pagou=nao' }[fez] ?? ''}` }).end();
  } else return false;
  return true;
}
