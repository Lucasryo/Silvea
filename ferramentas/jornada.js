/**
 * Um dia de verdade na clínica médica, do telefone ao caixa, gravando: a recepção marca quem nunca veio, a pessoa
 * chega, a médica atende, receita dois remédios e encerra, a recepção recebe, e o caixa do dia mostra o valor.
 *
 *   node ferramentas/jornada.js            # no computador
 *   node ferramentas/jornada.js 390        # no celular
 *
 * Precisa do servidor com os exemplos no ar (PORTA, 8081 se não disser). Cada vez cria um paciente novo, e pode
 * repetir no mesmo banco. Para no primeiro passo que não der certo, diz o que há na tela e guarda a foto em CAPTURAS.
 */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const prova = require('./agente/prova.js');

const LARGURA = Number(process.argv[2] || 1440);
const CELULAR = LARGURA < 700;
const PIN = '2468';
// O preço da Consulta nos exemplos, em centavos.
const VALOR = 35000;
const DOIS = [
  { nome: 'Losartana 50 mg', como: '1 comprimido de 12 em 12 horas por 30 dias', total: 60 },
  { nome: 'Dipirona 500 mg', como: '1 comprimido de 6 em 6 horas por 3 dias', total: 12 },
];
// Só letras, e outro a cada vez: a ficha de ontem não pode ser a de hoje.
const letras = [...Date.now().toString(26)].map((c) => String.fromCharCode(97 + parseInt(c, 26))).join('');
const NOME = `Jornada ${letras[0].toUpperCase()}${letras.slice(1)}`;

const NASCEU = new Date(Date.UTC(1950, 0, 1 + (Math.floor(Date.now() / 1000) % 15000))).toISOString().slice(0, 10);

const capturas = (process.env.CAPTURAS = path.resolve(process.env.CAPTURAS || path.join(__dirname, '../capturas')));
fs.mkdirSync(capturas, { recursive: true });

/** O que a pessoa que está na tela alcança, lido pela sessão dela. */
const le = (p, rota) => p.pagina.evaluate(async (r) => {
  const x = await fetch(`/api/v1${r}`);
  if (!x.ok) throw new Error(`${x.status} em ${r}`);
  return x.json();
}, rota);
/** Abre o horário da pessoa na grade, depois que a janela de antes saiu. */
const abre = async (p) => {
  await p.pagina.waitForFunction(() => !document.querySelector('dialog[open]'));
  await p.clica(new RegExp(`^${NOME}, 17:00`));
  await p.pagina.locator('dialog[open]').waitFor();
};
const reais = (c) => (c / 100).toLocaleString('pt-BR', { minimumFractionDigits: c % 100 ? 2 : 0 });

/** Uma pessoa por vez, cada uma no seu computador. Depois do primeiro passo que parou, ninguém mais anda. */
async function parte(nome, faz) {
  if (process.exitCode) return;
  await prova(async (p) => {
    // No celular o recado do passo anterior fica por cima do pé: a pessoa fecha e segue.
    const recado = p.pagina.getByRole('button', { name: 'Fechar recado' });
    // Ele pode estar chegando ou saindo na hora do toque: errou, a próxima volta olha de novo; sumiu, não há o que fechar.
    await p.pagina.addLocatorHandler(recado, () => recado.click({ force: true, timeout: 1000 }).catch(() => {}), { noWaitAfter: true });
    await faz(p);
    const quebrou = [...p.ruim].filter((r) => /^(erro da página|5\d\d )/.test(r));
    assert.deepEqual(quebrou, [], 'a tela ou o servidor quebrou no caminho');
    console.log(`certo: ${nome}`);
  }, { largura: LARGURA, prazo: 8000 });
}

(async () => {
  let hoje = '';
  let antes = 0;
  const caixa = async (p) => (await le(p, `/caixa?de=${hoje}&ate=${hoje}&limite=3000`));

  await parte('o caixa antes de tudo', async (p) => {
    await p.entra('nico@lumiar');
    const { fuso } = await le(p, '/clinica');
    hoje = new Intl.DateTimeFormat('en-CA', { timeZone: fuso }).format(new Date());
    antes = (await caixa(p)).somas.entrou;
  });

  await parte('a recepção cria a ficha, marca e diz que chegou', async (p) => {
    await p.entra('bia@lumiar');
    // Em feriado a clínica de exemplo está fechada, e a jornada é a mesma: a recepção abre o dia.
    await p.pagina.evaluate(async (dia) => {
      const { bloqueios } = await (await fetch(`/api/v1/agenda?de=${dia}&ate=${dia}`)).json();
      for (const b of bloqueios.filter((x) => !x.profissional_id && !x.sala_id)) await fetch(`/api/v1/agenda/bloqueios/${b.id}`, { method: 'DELETE', headers: { 'x-silvea': '1' } });
    }, hoje);
    await p.vai('/agenda');
    await p.clica(CELULAR ? 'Novo agendamento' : 'Marcar');
    await p.pagina.getByRole('combobox', { name: 'Paciente' }).fill(NOME);
    await p.clica(`Criar a ficha de ${NOME}`);
    await p.escreve('Nascimento', NASCEU);
    await p.escreve('Telefone', `119${String(Date.now()).slice(-8)}`);
    await p.clica('Particular');
    await p.clica('Criar a ficha');
    await p.clica(/^Consulta,? 45 min/);
    const quem = p.pagina.getByLabel('Com quem');
    await quem.selectOption(await quem.locator('option', { hasText: 'Marina' }).first().getAttribute('value'));
    await p.escreve('Dia', hoje);
    await p.escreve('Início', '17:00');
    await p.pagina.keyboard.press('Tab');
    await p.ve('Termina às 17:45');
    await p.clica(/^(Marcar às 17:00|Marcar mesmo assim|Encaixar)/);
    await p.ve(`Marcado: ${NOME}, hoje às 17:00, Dra. Marina`);
    await abre(p);
    await p.clica('Chegou');
    await p.ve(`${NOME}: chegou`);
  });

  await parte('a médica atende, receita dois remédios e encerra', async (p) => {
    await p.entra('marina@lumiar');
    await p.clica(`Atender ${NOME}`);
    await p.pagina.getByRole('textbox', { name: /^Evolução/ }).fill(`Veio para acompanhamento. Prescrevo ${DOIS.map((x) => `${x.nome.toLowerCase()} ${x.como}`).join(' e ')}.`);
    await p.clica('Receita');
    // Cada remédio no seu item, com a sua dose e a sua conta: o texto de um nunca entra no outro.
    await p.ve('2 remédios');
    const id = /\/receita\/([\w-]+)/.exec(p.pagina.url())[1];
    const folha = (await p.pagina.getByRole('region', { name: 'Como a folha sai' }).innerText()).replace(/\s+/g, ' ');
    for (const x of DOIS) assert.ok(folha.includes(`${x.nome} ${x.total} comprimidos ${x.como}`), `a folha não diz "${x.nome}, ${x.como}": ${folha}`);
    assert.equal((await le(p, `/receitas/${id}`)).situacao, 'rascunho');
    // Um PIN só: a receita sai assinada junto com a consulta, e a janela mostra antes o que ela diz.
    await p.clica('Pronta, voltar à consulta');
    await p.clica(/^Encerrar/);
    for (const x of DOIS) await p.ve(x.nome);
    await p.escreve('Seu PIN', PIN);
    await p.clica('Assinar a consulta e 1 papel');
    await p.ve('Encerrada às');
    const r = await le(p, `/receitas/${id}`);
    assert.equal(r.situacao, 'assinada');
    assert.deepEqual(r.itens.map((i) => ({ nome: i.nome, como: i.instrucao, total: i.quantidade })), DOIS);
  });

  await parte('a recepção recebe', async (p) => {
    await p.entra('bia@lumiar');
    await p.vai('/agenda');
    await abre(p);
    await p.clica(`Receber R$ ${reais(VALOR)}`);
    await p.ve('Como vai pagar');
    await p.clica('Dinheiro');
    await p.clica(`Receber R$ ${reais(VALOR)}`);
    await p.ve(`R$ ${reais(VALOR)} recebidos`);
  });

  await parte(`o caixa do dia mostra R$ ${reais(VALOR)}`, async (p) => {
    await p.entra('nico@lumiar');
    const c = await caixa(p);
    const dela = c.itens.filter((l) => l.paciente?.nome === NOME);
    assert.deepEqual(dela.map((l) => ({ tipo: l.tipo, valor: l.valor, forma: l.forma, situacao: l.situacao, dia: l.dia })), [{ tipo: 'entrada', valor: VALOR, forma: 'dinheiro', situacao: 'confirmado', dia: hoje }]);
    assert.equal(c.somas.entrou - antes, VALOR, 'o dia cresceu outro valor');
    await p.vai(`/caixa?dia=${hoje}`);
    await p.ve(`R$ ${reais(antes + VALOR)} entraram hoje`);
    await p.escreve('Nome, forma ou valor', NOME);
    const linha = (await p.pagina.getByRole('row').filter({ hasText: NOME }).innerText()).replace(/\s+/g, ' ');
    assert.ok(linha.includes(`Entrou R$ ${reais(VALOR)}`), linha);
  });
  if (!process.exitCode) console.log(`A jornada de ${NOME} fechou.`);
})();
