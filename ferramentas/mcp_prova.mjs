// Prova a IA ligada com o cliente oficial de MCP, o mesmo que os programas usam, nas duas épocas do protocolo.
// Lê, pede uma marcação, uma pessoa aprova pela API da tela, a consulta aparece na agenda e o passo é desfeito.
// Instale o cliente fora do repositório: npm i @modelcontextprotocol/sdk @modelcontextprotocol/client
// MCP_SDK=/pasta/onde/instalou node ferramentas/mcp_prova.mjs [http://lumiar.localhost:8081]
// Só na clínica de exemplo: liga o módulo, cria uma chave e desliga no fim.
import dns from 'node:dns';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';

// O Node não sabe, como o navegador sabe, que tudo que termina em .localhost é este computador.
const acha = dns.lookup;
dns.lookup = (nome, ...resto) => acha(nome.endsWith('.localhost') ? 'localhost' : nome, ...resto);

const base = process.argv[2] ?? 'http://lumiar.localhost:8081';
const pega = createRequire(`${process.env.MCP_SDK ?? process.cwd()}/x.js`);
const traz = (m) => import(pathToFileURL(pega.resolve(m)));
const { Client: Antes } = await traz('@modelcontextprotocol/sdk/client/index.js');
const { StreamableHTTPClientTransport: FioAntes } = await traz('@modelcontextprotocol/sdk/client/streamableHttp.js');
const { Client: Hoje, StreamableHTTPClientTransport: FioHoje } = await traz('@modelcontextprotocol/client');
const diz = (t, v = '') => console.log(`${t.padEnd(26)}${typeof v === 'string' ? v : JSON.stringify(v)}`);
const confere = (certo, o_que) => { if (!certo) throw new Error(`Falhou: ${o_que}`); };

// A pessoa da clínica, com a sessão da tela.
let cookie = '', passo = '';
async function tela(metodo, rota, corpo) {
  const r = await fetch(`${base}/api/v1${rota}`, { method: metodo, headers: { cookie, 'x-silvea': '1', ...(corpo && { 'content-type': 'application/json' }) }, ...(corpo && { body: JSON.stringify(corpo) }) });
  cookie = r.headers.getSetCookie().map((c) => c.split(';')[0]).join('; ') || cookie;
  passo = r.headers.get('x-passo') ? JSON.parse(decodeURIComponent(r.headers.get('x-passo'))).id : '';
  const t = await r.text();
  if (!r.ok) throw new Error(`${metodo} ${rota}: ${r.status} ${t}`);
  return t ? JSON.parse(t) : null;
}
await tela('POST', '/entrar', { email: 'sofia@lumiar.exemplo', senha: 'silvea-exemplo' });
for (const m of ['api', 'ia_ligada']) {
  const x = (await tela('GET', '/modulos')).itens.find((i) => i.id === m);
  if (x.estado !== 'ligado' || x.porcentagem < 100) await tela('PUT', `/modulos/${m}`, { estado: 'ligado', cargos: [], usuarios: [], porcentagem: 100, versao: x.versao });
}
const ia = await tela('POST', '/ligacoes/ia', { nome: 'Prova com o cliente oficial', alcance: ['agenda.ler', 'agenda.marcar'], modo: 'pede', dias: 1, pin: '2468' });
diz('Chave criada', `${ia.comeco}..., modo ${ia.modo}`);

const cabeca = { requestInit: { headers: { Authorization: `Bearer ${ia.chave}` } } };
const usa = async (c, name, args = {}) => { const r = await c.callTool({ name, arguments: args }); if (r.isError) throw new Error(`${name}: ${r.content[0].text}`); return r.structuredContent; };
try {
  for (const [epoca, c, fio] of [
    ['initialize (antes)', new Antes({ name: 'prova', version: '1' }), new FioAntes(new URL(`${base}/mcp`), cabeca)],
    ['server/discover (hoje)', new Hoje({ name: 'prova', version: '1' }, { versionNegotiation: { mode: { pin: '2026-07-28' } } }), new FioHoje(new URL(`${base}/mcp`), cabeca)],
  ]) {
    console.log(`\n${epoca}`);
    await c.connect(fio);
    diz('  servidor', `${c.getServerVersion()?.title}, protocolo ${c.getNegotiatedProtocolVersion?.() ?? fio.protocolVersion}`);
    const { tools } = await c.listTools();
    diz('  tools/list', tools.map((t) => t.name + (t.annotations.readOnlyHint ? '' : '*')).join(' '));
    confere(!tools.some((t) => t.name === 'ver_recebimentos'), 'ferramenta fora do alcance apareceu');
    diz('  prompts/list', (await c.listPrompts()).prompts.map((p) => p.name).join(' '));
    const aqui = await usa(c, 'ver_clinica');
    diz('  ver_clinica', `${aqui.clinica}, agora ${aqui.agora}`);
    const tipo = (await usa(c, 'ver_tipos_de_atendimento')).itens.find((t) => t.marca_por_fora);
    const de = new Date(Date.parse(aqui.agora) + 86_400_000).toISOString().slice(0, 10), ate = new Date(Date.parse(aqui.agora) + 8 * 86_400_000).toISOString().slice(0, 10);
    const vaga = (await usa(c, 'ver_horarios_livres', { tipo_id: tipo.id, de, ate })).itens[0];
    diz('  ver_horarios_livres', `${tipo.nome}, o primeiro é ${vaga.comeca_em}`);
    const p = await usa(c, 'marcar_horario', { paciente: { nome: 'Otto Lemos', telefone: '(11) 98888-0002' }, tipo_id: tipo.id, profissional_id: vaga.profissional_id, comeca_em: vaga.comeca_em, por_que: 'Prova com o cliente oficial.' });
    diz('  marcar_horario', `pedido ${p.pedido} ${p.situacao}, vence ${p.vence_em}`);
    const dia = vaga.comeca_em.slice(0, 10), naAgenda = async () => (await usa(c, 'ver_agenda', { de: dia, ate: dia })).itens.filter((x) => x.comeca_em === vaga.comeca_em && x.profissional_id === vaga.profissional_id && x.situacao !== 'cancelado').length;
    const antes = await naAgenda();
    confere(antes === 0, 'marcou sem ninguém aprovar');
    diz('  agenda antes do sim', `${antes} horário`);
    const x = (await tela('GET', '/ligacoes/ia/pedidos')).itens.find((i) => i.numero === p.pedido);
    await tela('POST', `/ligacoes/ia/pedidos/${x.id}/aprovar`, { versao: x.versao, visto: x.visto });
    const foi = passo;
    const depois = await naAgenda();
    confere(depois === 1, 'aprovado e não apareceu na agenda');
    diz('  agenda depois do sim', `${depois} horário`);
    diz('  ver_pedidos', (await usa(c, 'ver_pedidos', { pedido: p.pedido })).itens[0].situacao);
    const volta = await tela('GET', `/passos/${foi}/desfazer`);
    await tela('POST', `/passos/${foi}/desfazer`, { versao: volta.versao, motivo: 'Fim da prova' });
    diz('  desfeito, ver_pedidos', (await usa(c, 'ver_pedidos', { pedido: p.pedido })).itens[0].situacao);
    confere((await naAgenda()) === 0, 'desfeito e ainda na agenda');
    await c.close();
  }
} finally {
  await tela('DELETE', `/ligacoes/chaves/${ia.id}`, { motivo: 'Fim da prova' });
}
const r = await fetch(`${base}/mcp`, { method: 'POST', headers: { 'content-type': 'application/json', authorization: `Bearer ${ia.chave}` }, body: '{"jsonrpc":"2.0","id":1,"method":"ping"}' });
confere(r.status === 401, 'chave cortada ainda entra');
diz('\nChave cortada', `${r.status}`);
