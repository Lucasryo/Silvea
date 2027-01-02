/**
 * O que o painel manda no site: os planos, as frases que falam deles, o preço e os dados da empresa. Cada pedaço nasce de
 * um molde daqui. Quem o escreve em quem visita é `servidor/silvea/src/vitrine.rs`, com os mesmos moldes e o que está no
 * painel agora. Aqui ele nasce com `no-site.json`, que só aparece se o painel não responder, e na prévia do painel.
 * As duas contas são provadas iguais por `src/vitrine/planos-prova.json`.
 *
 * Nada daqui lê arquivo: o painel também usa. Valor de fora entra sempre como texto, por `e`.
 */
export const e = (t) => String(t).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const enche = (molde, v) => molde.replace(/%(\w+)%/g, (_, k) => v[k]);

const T = null;
/** Linha: o que é e o módulo do servidor, quando há. Quem tem cada uma sai de `planos.fora`, no painel. `#pessoas` é o tamanho. */
export const COMPARA = [
  ['Tamanho', [['Pessoas com acesso, contando a recepção', '#pessoas']]],
  ['Assistente', [['Pede, e a Silvea faz', 'assistente'], ['Ditar a evolução', 'ditado']]],
  ['Atendimento', [
    ['O sistema da sua profissão', 'prontuario'], ['Documentos em PDF', 'documentos'], ['Assinatura com o seu certificado A1', T],
    ['Link do paciente no celular', T], ['Assinar tudo de uma vez', 'assinar_lote'],
  ]],
  ['Agenda e retorno', [
    ['Agenda, encaixe e lista de espera', 'agenda'], ['Confirmação com mensagem pronta', 'whatsapp'], ['Retorno no prazo', 'retorno_no_prazo'],
    ['Paciente marca pelo link', 'agendamento_online'], ['Rotinas com a mensagem pronta', 'rotinas'], ['Campanha pronta para quem autorizou', 'campanhas'],
  ]],
  ['Dinheiro', [
    ['Caixa, contas e recibo', T], ['Pix com QR e valor certo', 'pix'], ['Convênios, do feito ao pago', T],
    ['Pix que se confirma sozinho', 'pix_automatico'], ['Repasse de cada profissional', 'repasses'], ['Previsão de caixa', 'previsao_caixa'],
    ['Pasta do contador', 'pasta_contador'], ['Margem de cada procedimento', 'margem'], ['Desconto aprovado por outra pessoa', T],
  ]],
  ['Casa em ordem', [
    ['Estoque com lote e validade', 'estoque'], ['Vigilância em dia, pronta para o fiscal', 'vigilancia'], ['Ligação com outros sistemas', 'api'],
  ]],
  ['Segurança', [
    ['Acesso por cargo e histórico', 'permissoes'], ['Desfazer', T], ['Levar todos os dados embora', 'levar_dados'],
  ]],
];
/** Já entra na divisão dos planos, mas o site não mostra enquanto não funcionar para a clínica. Ligou, a linha sobe para `COMPARA`. */
export const AINDA_NAO = ['telemedicina', 'ia_conversa', 'ia_escrita', 'ia_numeros', 'consulta_falada', 'ia_ligada'];

/** O que o cartão conta. `base` é de quem não tem plano menor ao lado; `mais`, o que um plano tem e o menor não. */
const DESTAQUES = {
  base: [
    ['O sistema da sua profissão', ['prontuario']], ['Assistente que marca e cobra', ['assistente']], ['Agenda, espera e confirmação', ['agenda']],
    ['Assinatura com o seu certificado A1', []], ['Caixa, recibo e Pix com QR', ['pix']], ['Link do paciente no celular', []],
  ],
  mais: [
    ['Pix que se confirma sozinho', ['pix_automatico']], ['Rotinas com a mensagem pronta', ['rotinas']], ['Paciente marca pelo link', ['agendamento_online']],
    ['Assinar tudo de uma vez', ['assinar_lote']], ['Repasse de cada profissional', ['repasses']], ['Previsão de caixa e pasta do contador', ['previsao_caixa', 'pasta_contador']],
    ['Previsão de caixa', ['previsao_caixa']], ['Pasta do contador', ['pasta_contador']],
    ['Campanha pronta para quem autorizou', ['campanhas']], ['Margem de cada procedimento', ['margem']], ['Ligação com outros sistemas', ['api']],
  ],
  /** Quantas linhas cabem no cartão. O que passa vira a última. */
  cabem: 7,
};

/** As profissões, como o site as chama no meio de uma frase. Quais delas a venda aceita, quem diz é o painel. */
const AREAS = [
  ['medica', 'clínica médica'], ['odonto', 'odontologia'], ['nutricao', 'nutrição'], ['veterinaria', 'veterinária'], ['psicologia', 'psicologia'], ['fisioterapia', 'fisioterapia'],
  ['fono', 'fonoaudiologia'], ['terapia_ocupacional', 'terapia ocupacional'], ['estetica', 'estética'], ['podologia', 'podologia'],
];

export const MOLDES = {
  destaques: DESTAQUES,
  compara: COMPARA,
  areas: AREAS,
  /** A classe da página ou do cartão de uma profissão que ainda não se assina: o estilo troca o botão de assinar pelo de avisar. */
  fechada: ' fechada',
  /** Com uma profissão só à venda, o botão da inicial já a leva escolhida. */
  so_uma: 'data-area="%x%"',
  vende_todas: 'Escolha a sua.', vende: 'Hoje você assina como %x%. Nas outras, deixe o seu e-mail e a Silvea avisa quando abrir.',
  cartao: `
          <li data-revela%classe%><%h%>%nome%</%h%><p class="tamanho">%tamanho%</p><p>%texto%</p>
            <div class="preco" data-preco="%id%">%preco%</div>
            <a class="bt" href="/abrir/" data-abrir data-plano="%id%">%botao%</a>
            <p class="antes">%antes%</p><ul>%mais%</ul></li>`,
  /** O que o botão promete. Com a entrada por pedido ninguém assina na hora: a pessoa deixa o contato. */
  assinar: 'Assinar agora', pedir: 'Pedir acesso', assinar_o: 'Assinar o %nome%', pedir_o: 'Pedir o %nome%',
  item: '<li>%x%</li>',
  sem_preco: '<p class="sem">Você vê o valor do mês antes de pagar.</p>',
  preco: '<p class="valor">%era%<b>%hoje%</b> por mês</p><p class="quando">%quando%</p>',
  era: '<s><span class="so-leitor">De </span>%cheio%</s><span class="so-leitor"> por </span>',
  partir: '<span class="partir ja" data-partir>A partir de <b>%hoje%</b> por mês%fim%</span>',
  partir_fim: '<small>%x%</small>',
  sem_partir: '<span class="partir" data-partir>%x%</span>',
  tabela: `<table>
          <caption class="so-leitor">O que vem em cada plano da Silvea</caption>
          <thead><tr><th scope="col"><span class="so-leitor">Recurso</span></th>%planos%</tr></thead>
%grupos%
        </table>`,
  coluna: '<th scope="col">%x%</th>',
  grupo: '          <tbody><tr><th scope="rowgroup" colspan="%colunas%">%nome%</th></tr>%linhas%</tbody>',
  linha: '<tr><th scope="row">%nome%</th>%celulas%</tr>',
  tem: '<td><i class="tem"></i><span class="so-leitor">Incluído</span></td>',
  nao: '<td><i class="nao"></i><span class="so-leitor">Não incluído</span></td>',
  celula: '<td>%x%</td>',
  pix: '<p class="sub">%x%</p>',
  dono: '<p class="letras">%x%</p>',
  quem_somos: '<p class="responde">%x%</p>',
  email: 'E-mail: <a href="mailto:%x%">%x%</a>.',
};

/** `19900` vira `R$ 199`, e `15920` vira `R$ 159,20`. */
export const reais = (c) => {
  const inteiro = String(Math.trunc(c / 100)).replace(/\B(?=(\d{3})+$)/g, '.');
  return `R$\u00a0${inteiro}${c % 100 ? `,${String(c % 100).padStart(2, '0')}` : ''}`;
};
const lista = (l) => (l.length > 1 ? `${l.slice(0, -1).join(', ')} e ${l.at(-1)}` : (l[0] ?? ''));
export const tamanho = (ate) => (ate === null ? 'Pessoas sem limite' : ate === 1 ? '1 pessoa com acesso' : `Até ${ate} pessoas com acesso`);
/** O que se diz de um plano que nasceu sem frase no painel. */
export const paraQuem = (ate) => (ate === 1 ? 'Para quem atende sozinho.' : ate === null ? 'Para a casa que não quer contar acesso.' : 'Para a equipe que divide a mesma agenda.');
/** Quem escreve no painel esquece o ponto, e as duas frases do cartão virariam uma. */
const ponto = (t) => (/[.!?:…]$/.test(t) ? t : `${t}.`);
const tem = (p, m) => m === null || !p.fora.includes(m);
const DO_SITE = COMPARA.flatMap(([, l]) => l.map(([, m]) => m)).filter((m) => m && m !== '#pessoas');
/** Tudo o que o site mostra no plano de antes também está neste? */
const leva = (p, antes) => DO_SITE.every((m) => tem(p, m) || !tem(antes, m));

function mais(p, antes) {
  const usados = new Set();
  const pega = (l) => l.filter(([, ms]) => {
    if (!ms.every((m) => tem(p, m)) || ms.some((m) => usados.has(m)) || (antes && ms.some((m) => tem(antes, m)))) return false;
    ms.forEach((m) => usados.add(m));
    return true;
  }).map(([t]) => t);
  const l = antes ? pega(DESTAQUES.mais) : [...pega(DESTAQUES.base), ...pega(DESTAQUES.mais)];
  const { cabem } = DESTAQUES;
  return l.length > cabem ? [...l.slice(0, cabem - 1), `E mais ${l.length - cabem + 1}, na comparação`] : l;
}
const antesDe = (p, antes, tantos) => (!antes ? 'Já vem com' : tantos ? `Tudo do plano ${antes.nome}, e` : `Tudo do plano ${antes.nome}, para mais gente`);

const quanto = (p, cupom) => {
  if (!p.preco) return null;
  const com = cupom?.precos[p.id];
  return com !== undefined && com < p.preco ? { hoje: com, cheio: p.preco } : { hoje: p.preco, cheio: null };
};
const depois = (meses, cheio) => (meses ? `${meses === 1 ? 'no primeiro mês' : `por ${meses} meses`}, depois ${reais(cheio)}` : '');
function preco(p, cupom) {
  const q = quanto(p, cupom);
  if (!q) return MOLDES.sem_preco;
  const frase = (q.cheio && depois(cupom.meses, q.cheio)) || 'Sem fidelidade';
  const quando = p.pessoa ? `${frase}. Cada pessoa a mais, ${reais(p.pessoa)}.` : frase;
  return enche(MOLDES.preco, { era: q.cheio ? enche(MOLDES.era, { cheio: reais(q.cheio) }) : '', hoje: reais(q.hoje), quando: e(quando) });
}
/** O cartão de um plano, como sai na página. `antes` é o vizinho de baixo, com quem ele se compara. */
export function cartao(p, vizinho, cupom, h = 'h3', aberta = true) {
  const antes = vizinho && leva(p, vizinho) ? vizinho : null;
  const l = mais(p, antes);
  return enche(MOLDES.cartao, {
    h, id: e(p.id), nome: e(p.nome), botao: enche(aberta ? MOLDES.assinar_o : MOLDES.pedir_o, { nome: e(p.nome) }), classe: p.destaque ? ' class="meio"' : '', tamanho: tamanho(p.ate), texto: e([p.para || paraQuem(p.ate), p.resolve].filter(Boolean).map(ponto).join(' ')),
    preco: preco(p, cupom), antes: e(antesDe(p, antes, l.length)), mais: l.map((x) => enche(MOLDES.item, { x: e(x) })).join(''),
  });
}
const cartoes = (planos, cupom, h, aberta) => planos.map((p, i) => cartao(p, planos[i - 1], cupom, h, aberta)).join('');

function tabela(planos) {
  const cabe = (n) => (n === null ? 'Sem limite' : n === 1 ? '1' : `Até ${n}`);
  const grupos = COMPARA.map(([nome, linhas]) => {
    // Recurso que não está em plano nenhum não se anuncia.
    const vivas = linhas.filter(([, m]) => m === '#pessoas' || planos.some((p) => tem(p, m)));
    if (!vivas.length) return null;
    return enche(MOLDES.grupo, {
      colunas: planos.length + 1, nome: e(nome),
      linhas: vivas.map(([n, m]) => enche(MOLDES.linha, { nome: e(n), celulas: planos.map((p) => (m === '#pessoas' ? enche(MOLDES.celula, { x: cabe(p.ate) }) : tem(p, m) ? MOLDES.tem : MOLDES.nao)).join('') })).join(''),
    });
  }).filter((x) => x !== null);
  return enche(MOLDES.tabela, { planos: planos.map((p) => enche(MOLDES.coluna, { x: e(p.nome) })).join(''), grupos: grupos.join('\n') });
}

/** Em que planos um recurso está, na ordem do site: `todos`, `desde` um deles, só `nestes`, ou nulo. */
function onde(planos, m) {
  const com = planos.map((p) => tem(p, m));
  const nomes = planos.filter((_, i) => com[i]).map((p) => p.nome);
  if (!nomes.length) return null;
  if (nomes.length === planos.length) return { como: 'todos', nomes };
  const primeiro = com.indexOf(true);
  return { como: nomes.length > 1 && com.slice(primeiro).every(Boolean) ? 'desde' : 'nestes', nomes };
}
const nos = (o) => (o.nomes.length > 1 ? `nos planos ${lista(o.nomes)}` : `no plano ${o.nomes[0]}`);
/** Onde está um recurso, no meio de uma frase. */
const vem = (planos, m) => {
  const o = onde(planos, m);
  return !o ? 'em plano combinado à parte' : o.como === 'todos' ? 'em qualquer plano' : o.como === 'desde' ? `a partir do plano ${o.nomes[0]}` : nos(o);
};
const maiuscula = (t) => t.charAt(0).toUpperCase() + t.slice(1);
const QUANTOS = ['Nenhum plano', 'Um plano só', 'Dois planos', 'Três planos', 'Quatro planos'];

/** As frases que falam dos planos, sem marca nenhuma: quem escreve na página cuida de como o texto entra ali. */
export function frases(planos) {
  const vende = planos.some((p) => p.pessoa);
  const muda = planos.length > 1;
  const maior = planos.some((p) => p.ate === null) ? null : Math.max(...planos.map((p) => p.ate));
  const pix = onde(planos, 'pix_automatico');
  const fala = 'com o banco ligado, a conta fecha quando o Pix cai.';
  const cada = (p, i) => {
    const n = p.ate === null ? 'não tem limite de pessoas' : p.ate === 1 ? 'é para 1 pessoa' : i ? `vai até ${p.ate}` : `vai até ${p.ate} pessoas`;
    return `${i ? 'o' : 'O plano'} ${p.nome} ${n}`;
  };
  const curto = (p, i) => `${p.nome} ${p.ate === null ? 'sem limite de pessoas' : i ? `até ${p.ate}` : p.ate === 1 ? 'para 1 pessoa' : `até ${p.ate} pessoas`}`;
  return {
    'planos-titulo': `${QUANTOS[planos.length] ?? 'Os planos'}. ${planos.every((p) => tem(p, 'assistente')) ? (muda ? 'O Assistente vem em todos.' : 'O Assistente vem junto.') : muda ? 'Escolha o do tamanho da casa.' : 'Sem fidelidade.'}`,
    'planos-resumo': lista(planos.map(curto)),
    'planos-cabem': lista(planos.map(cada)),
    'planos-linha': planos.map((p) => `${p.nome}, ${tamanho(p.ate).toLowerCase()}${p.preco ? `, ${reais(p.preco)} por mês` : ''}`).join('; '),
    'falta-lugar': [muda && 'muda de plano', vende && 'põe pessoas a mais'].filter(Boolean).join(' ou ') || 'fala com a gente',
    'mais-gente': maior === null ? 'Equipe grande? Fale com a gente' : `Mais de ${maior} ${maior === 1 ? 'pessoa' : 'pessoas'}? Fale com a gente`,
    'pix-onde': !pix ? '' : pix.como === 'todos' ? maiuscula(fala) : `${pix.como === 'desde' ? `Do plano ${pix.nomes[0]} para cima` : maiuscula(nos(pix))}, ${fala}`,
    'leva-repasses': vem(planos, 'repasses'),
    'leva-campanhas': vem(planos, 'campanhas'),
    'leva-contador': vem(planos, 'pasta_contador'),
  };
}

function partir(planos, cupom, texto) {
  const contas = planos.map((p) => quanto(p, cupom)).filter((q) => q !== null);
  if (!contas.length) return enche(MOLDES.sem_partir, { x: e(texto) });
  const menor = contas.reduce((a, b) => (a.hoje <= b.hoje ? a : b));
  const fim = menor.cheio ? depois(cupom.meses, menor.cheio) : '';
  return enche(MOLDES.partir, { hoje: reais(menor.hoje), fim: fim ? enche(MOLDES.partir_fim, { x: e(fim) }) : '' });
}

/** Quem responde pela Silvea, com o que já se sabe. O que falta não vira linha. */
export const dono = (c) => [c.razao_social, c.cnpj && `CNPJ ${c.cnpj}`, c.endereco].filter(Boolean).join(', ');
const cita = (t) => JSON.stringify(t).replace(/</g, '\\u003c');

/** O pedaço que fecha uma profissão. */
export const fecha = (area) => `fecha-${area.replaceAll('_', '-')}`;
/** O que a página diz das profissões, conforme as que a venda aceita. */
function daVenda(areas) {
  const nomes = AREAS.filter(([id]) => areas.includes(id)).map(([, n]) => n);
  return {
    ...Object.fromEntries(AREAS.map(([id]) => [fecha(id), areas.includes(id) ? '' : MOLDES.fechada])),
    'so-uma': areas.length === 1 ? enche(MOLDES.so_uma, { x: e(areas[0]) }) : '',
    vende: nomes.length === AREAS.length ? MOLDES.vende_todas : enche(MOLDES.vende, { x: lista(nomes) }),
  };
}

/** Todos os pedaços da página, pelo nome. `v` é o que o painel manda: `{ planos, cupom, empresa, aberta, areas }`. */
export function pedacos({ planos, cupom = null, empresa, aberta = true, areas = ['medica'] }) {
  const quem = dono(empresa);
  const linhas = [quem && `Quem responde pela Silvea: ${e(quem)}.`, empresa.encarregado && `Encarregado pelos dados pessoais: ${e(empresa.encarregado)}.`, empresa.email && enche(MOLDES.email, { x: e(empresa.email) })].filter(Boolean);
  const f = frases(planos);
  const comPreco = planos.filter((p) => p.preco);
  return {
    ...f,
    ...daVenda(areas),
    'cartoes-h2': cartoes(planos, cupom, 'h2', aberta),
    'cartoes-h3': cartoes(planos, cupom, 'h3', aberta),
    assinar: aberta ? MOLDES.assinar : MOLDES.pedir,
    tabela: tabela(planos),
    pix: f['pix-onde'] && enche(MOLDES.pix, { x: e(f['pix-onde']) }),
    partir: partir(planos, cupom, 'Por mês, sem fidelidade.'),
    dono: empresa.razao_social || empresa.cnpj ? enche(MOLDES.dono, { x: e(quem) }) : '',
    'quem-somos': linhas.length ? enche(MOLDES.quem_somos, { x: linhas.join('<br />') }) : '',
    /* Pedaços dos dados da busca: entram no meio do objeto, com a vírgula no fim. */
    ofertas: comPreco.length ? `"offers":[${comPreco.map((p) => `{"@type":"Offer","name":${cita(p.nome)},"price":"${Math.trunc(p.preco / 100)}.${String(p.preco % 100).padStart(2, '0')}","priceCurrency":"BRL","category":"subscription"}`).join(',')}],` : '',
    empresa: [empresa.razao_social && `"legalName":${cita(empresa.razao_social)},`, empresa.cnpj && `"taxID":${cita(empresa.cnpj)},`, empresa.endereco && `"address":${cita(empresa.endereco)},`, empresa.email && `"email":${cita(empresa.email)},`].filter(Boolean).join(''),
  };
}

/* ---------- os lugares marcados ---------- */
/**
 * `{{nome|o que aparece sem o painel|}}`. Antes do nome pode vir como o valor entra: `html:` é pedaço pronto, `cru:` é arquivo
 * de texto e `json:` é dentro de aspas. Sem nada, é texto de página, e o servidor cuida dos sinais.
 */
export const marca = (nome, reserva, como = '') => `{{${como && `${como}:`}${nome}|${reserva}|}}`;
const MARCA = /\{\{[a-z0-9:-]+\|([\s\S]*?)\|\}\}/g;
/** A página sem marca nenhuma, com o texto de reserva no lugar: é a que o Vite mostra e a que os testes leem. */
export const semMarca = (t) => t.replace(MARCA, '$1');
