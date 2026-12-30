// A assinatura da Silvea no servidor de mentira. Os valores são inventados de propósito, todos com o mesmo algarismo: não são preço.
// Troque o estado com PUT /falso {"assinatura": "atrasada"}, ou comece com ASSINATURA=atrasada. Os nomes estão em ESTADOS.
// A página de pagamento também é de mentira, em /falso/pagina: dali se paga, o cartão é recusado, ou se volta sem pagar.
const dia = (iso, n) => new Date(Date.parse(`${iso}T12:00:00Z`) + n * 864e5).toISOString().slice(0, 10);
const madrugada = (d) => `${d}T06:00:00Z`;
const VALOR = { essencial: 11100, clinica: 22200, rede: 33300 };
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
  cancelando: (h) => ({ teste: null, assinatura: assina({ pago_ate: dia(h, 14), cancela_em: dia(h, 14) }), faturas: [fatura(h, 0)] }),
  atrasada: (h) => ({ teste: null, assinatura: assina({ situacao: 'atrasada', pago_ate: dia(h, -3), atrasada_desde: dia(h, -3) }), faturas: [fatura(h, 0, { situacao: 'perdida', paga_em: null, de: dia(h, -3), ate: dia(h, 27) }), fatura(h, 1)] }),
  marcaleitura: (h) => ({ teste: null, assinatura: assina({ situacao: 'atrasada', pago_ate: dia(h, -9), atrasada_desde: dia(h, -9), leitura_em: madrugada(dia(h, 1)) }), faturas: [fatura(h, 0, { situacao: 'perdida', paga_em: null }), fatura(h, 1)] }),
  leitura: (h) => ({ teste: null, so_leitura: true, assinatura: assina({ situacao: 'atrasada', pago_ate: dia(h, -12), atrasada_desde: dia(h, -12) }), faturas: [fatura(h, 0, { situacao: 'perdida', paga_em: null }), fatura(h, 1)] }),
  leiturateste: (h) => ({ teste: { ate: dia(h, -8), dias: -8 }, comeca_em: null, so_leitura: true }),
  parada: (h) => ({ teste: null, so_leitura: true, assinatura: assina({ cobra_em: dia(h, 14), pago_ate: dia(h, 14) }), faturas: [fatura(h, 0)] }),
  cancelada: (h) => ({ teste: null, comeca_em: null, assinatura: assina({ situacao: 'cancelada', pago_ate: dia(h, -4), atrasada_desde: dia(h, -4) }), faturas: [fatura(h, 1)] }),
};
let onde = ESTADOS[process.env.ASSINATURA] ? process.env.ASSINATURA : 'desligada';
let plano = 'clinica';
/** Pagou lá fora: o servidor só fica sabendo depois de algumas perguntas, como na vida. */
let chega = null;

export function troca(estado) {
  if (!ESTADOS[estado]) return false;
  [onde, chega] = [estado, null];
  return true;
}
function conta(h, pessoas) {
  const v = { ligada: true, so_leitura: false, teste: { ate: dia(h, 10), dias: 10 }, plano: { id: 'clinica', nome: NOME.clinica }, pessoas, assinatura: null, comeca_em: dia(h, 11), abertas: false, faturas: [], termos: TERMOS, ...ESTADOS[onde](h) };
  if (['marcada', 'ativa'].includes(onde)) Object.assign(v.assinatura, { plano: { id: plano, nome: NOME[plano] }, valor: VALOR[plano] });
  return { ...v, planos: Object.keys(VALOR).map((id) => ({ id, nome: NOME[id], valor: VALOR[id], ate: { essencial: 3, clinica: 15, rede: null }[id], cabe: id !== 'essencial' || pessoas <= 3 })) };
}
/** O que o `/eu` ganha. Só para quem cuida do sistema. */
export function noEu(h) {
  const v = conta(h, 1), s = v.assinatura;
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
  ['POST', '/teste/visto', 'ConfigurarModulos', () => {}],
  ['GET', '/plano', 'ConfigurarModulos', ({ c }) => ({ plano: { id: 'clinica', nome: NOME.clinica }, limites: [
    { id: 'pessoas', nome: 'Pessoas que entram', usado: c.usuarios.length, teto: 15, passou: 'barra', renova_em: null }, { id: 'arquivos_mb', nome: 'Arquivos', usado: 9800, teto: 10240, passou: 'avisa', renova_em: null },
    { id: 'mensagens_mes', nome: 'Mensagens automáticas', usado: 120, teto: 1000, passou: 'avisa', renova_em: `${dia(`${hoje().slice(0, 7)}-28`, 5).slice(0, 7)}-01` }, { id: 'profissionais', nome: 'Quem atende', usado: 3, teto: null, passou: 'barra', renova_em: null },
  ] })],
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
