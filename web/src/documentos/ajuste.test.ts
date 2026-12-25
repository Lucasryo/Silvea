import { describe, expect, it } from 'vitest';
import { aceita, ajusta, confere, desenha, exemplos, limpaCampos, type Folha } from './ajuste';
import { DO_ANIMAL, pedacos, SOZINHOS } from './texto';

const folha = (texto: string, norma?: Folha['norma'], conhecidos = SOZINHOS): Folha => ({ texto, conhecidos, norma });
const ATESTADO = 'Atesto que [nome do paciente] esteve em consulta nesta clínica em [data], das [hora de chegada] às [hora de saída], e precisa de [dias de afastamento] de afastamento.';
const COM_CID = `${ATESTADO}\n\nCID: [cid].\n\nFico à disposição, [profissional].`;
const TERMO = 'Eu, [nome do paciente], ouvi de [profissional] a explicação sobre [procedimento]. Entendi os riscos, tirei minhas dúvidas e concordo. Sei que posso mudar de ideia antes de começar.';
const PE = 'Para [nome do paciente]:\n\n[cuidados]\n\nO paciente olha os pés todos os dias. Pacientes com diabetes voltam em [prazo]. PACIENTE sem dor também.';
const SAUDE = 'Atesto o bom estado do animal identificado acima.\n\nImunizações: [imunizações].\n\n[data]';
const NORMA = { texto: SAUDE, nomes: ['Resolução CFMV 1321/2020'] };

/** Aceita tudo, uma parte por vez, como a pessoa faz. */
function tudo(frase: string, f: Folha): string {
  let { partes } = ajusta(frase, f);
  let texto = f.texto;
  while (partes.length) ({ texto, partes } = aceita(texto, partes, partes.length > 1 ? 1 : 0));
  return texto;
}
const campos = (t: string): string[] => pedacos(t).flatMap((p) => ('campo' in p ? [p.campo] : []));

describe('tirar', () => {
  it('sai a linha inteira, sem deixar buraco', () => {
    expect(tudo('tira o CID', folha(COM_CID))).toBe(`${ATESTADO}\n\nFico à disposição, [profissional].`);
    expect(tudo('Pode tirar o cid, por favor.', folha(COM_CID))).toBe(`${ATESTADO}\n\nFico à disposição, [profissional].`);
  });
  it('sai só o trecho, e a frase continua inteira', () => {
    expect(tudo('tira a data', folha(ATESTADO))).toBe(ATESTADO.replace(' em [data]', ''));
    expect(tudo('tira a parte do afastamento', folha(ATESTADO))).toBe('Atesto que [nome do paciente] esteve em consulta nesta clínica em [data], das [hora de chegada] às [hora de saída].');
    expect(tudo('tira minhas dúvidas', folha(TERMO))).toContain('Entendi os riscos e concordo.');
  });
  it('diz o que vai junto', () => {
    const r = ajusta('tira a hora de saída', folha(ATESTADO));
    expect(r.partes).toHaveLength(1);
    expect(r.partes[0]!.aviso).toBe('Leva junto [hora de chegada].');
  });
  it('parágrafo e frase pelo lugar', () => {
    expect(tudo('tira o último parágrafo', folha(COM_CID))).toBe(`${ATESTADO}\n\nCID: [cid].`);
    expect(tudo('apaga a última frase', folha(TERMO))).toMatch(/concordo\.$/);
    expect(ajusta('tira o quinto parágrafo', folha(COM_CID)).nao).toEqual(['Esta folha não tem o quinto parágrafo.']);
  });
  it('o que desmonta a frase ou não existe, ela diz', () => {
    for (const x of ['tira o nome do paciente', 'tira a consulta', 'tira o telefone', 'tira a única frase', 'tira o primeiro parágrafo']) {
      const r = ajusta(x, folha(ATESTADO));
      expect([x, r.partes.length, r.nao.length]).toEqual([x, 0, 1]);
    }
  });
});

describe('trocar', () => {
  it('troca no texto, no plural e na maiúscula, e o campo fica', () => {
    const r = ajusta('troca paciente por cliente', folha(PE));
    expect(r.partes.map((p) => p.entra)).toEqual(['cliente', 'Clientes', 'CLIENTE']);
    expect(r.notas).toEqual(['[nome do paciente] é campo e fica como está.']);
    expect(tudo('troca paciente por cliente', folha(PE))).toContain('Para [nome do paciente]:');
  });
  it('só dentro de um campo, não troca nada', () => {
    const r = ajusta('troca paciente por cliente', folha(ATESTADO));
    expect(r.partes).toEqual([]);
    expect(r.nao[0]).toBe('"paciente" só aparece dentro de [nome do paciente], e o campo fica inteiro.');
  });
  it('campo do sistema não vira texto, e campo por campo vai inteiro', () => {
    expect(ajusta('troca a data por ontem', folha(ATESTADO))).toMatchObject({ partes: [], nao: ['[data] se preenche sozinho e não vira texto.'] });
    expect(tudo('troca a data por nascimento', folha(ATESTADO))).toContain('clínica em [nascimento], das');
    expect(tudo('troca [cuidados] por orientações', folha(PE))).toContain('[orientações]');
  });
  it('outros jeitos de falar', () => {
    for (const x of ['onde diz riscos, põe perigos', 'em vez de riscos coloca perigos', 'substitua "riscos" por "perigos"', 'muda a palavra riscos para perigos']) expect(tudo(x, folha(TERMO))).toBe(TERMO.replace('riscos', 'perigos'));
  });
  it('o nome CID não some, porque é ele que pede a autorização', () => {
    expect(ajusta('troca CID por código', folha(COM_CID)).partes).toEqual([]);
  });
  it('avisa quando a palavra de antes não combina', () => {
    expect(ajusta('troca paciente por pessoa', folha(PE)).partes[0]!.aviso).toBe('Veja se "o", antes dela, ainda combina.');
    expect(ajusta('troca clínica por consultório', folha(ATESTADO)).partes[0]!.aviso).toContain('"nesta"');
  });
  it('nenhuma palavra trocada ou tirada quebra um campo, em folha nenhuma', () => {
    for (const t of [ATESTADO, COM_CID, TERMO, PE, SAUDE]) {
      for (const w of new Set(t.match(/[\p{L}]+/gu))) {
        const f = folha(t);
        const r = ajusta(`troca ${w} por ze]b[ra`, f);
        for (const p of r.partes) {
          const depois = campos(t.slice(0, p.ini) + p.entra + t.slice(p.fim));
          const antes = campos(t);
          expect([w, depois.length]).toEqual([w, antes.length]);
          expect(antes.filter((c) => SOZINHOS.includes(c)).every((c) => depois.includes(c))).toBe(true);
        }
        for (const p of ajusta(`tira ${w}`, f).partes) {
          const fica = t.slice(0, p.ini) + t.slice(p.fim);
          expect(limpaCampos(fica)).toBe(fica);
          expect(limpaCampos(t.slice(p.ini, p.fim))).toBe(t.slice(p.ini, p.fim));
        }
      }
    }
  });
});

describe('pôr no lugar', () => {
  it('a data no alto: a linha sozinha muda, a da frase fica', () => {
    const r = ajusta('põe a data no alto', folha(ATESTADO));
    expect(r.notas[0]).toBe('[data] continua também na frase onde já estava.');
    expect(tudo('põe a data no alto', folha(ATESTADO))).toBe(`[data]\n\n${ATESTADO}`);
    expect(tudo('coloca a data em cima', folha(SAUDE))).toBe('[data]\n\nAtesto o bom estado do animal identificado acima.\n\nImunizações: [imunizações].');
    expect(tudo('muda o cid para o alto', folha(COM_CID))).toMatch(/^CID: \[cid\]\.\n\nAtesto/);
  });
  it('parágrafo para o fim, e o que já está lá', () => {
    expect(tudo('passa o primeiro parágrafo para o fim', folha(SAUDE))).toBe('Imunizações: [imunizações].\n\n[data]\n\nAtesto o bom estado do animal identificado acima.');
    expect(ajusta('põe a data no fim', folha(SAUDE)).nao).toEqual(['Isso já está no fim.']);
  });
});

describe('acrescentar', () => {
  it('a frase da pessoa, antes do fecho', () => {
    expect(tudo('acrescenta que precisa de acompanhante', folha(ATESTADO))).toBe(`${ATESTADO} Precisa de acompanhante.`);
    expect(tudo('acrescenta que precisa de acompanhante', folha(COM_CID))).toContain('CID: [cid].\n\nPrecisa de acompanhante.\n\nFico à disposição');
    expect(tudo('inclui "Válido por [prazo]."', folha(ATESTADO))).toBe(`${ATESTADO} Válido por [prazo].`);
  });
  it('campo do sistema e pergunta nova', () => {
    expect(tudo('acrescenta o cpf', folha(ATESTADO))).toBe(`${ATESTADO}\n\nCPF: [CPF]`);
    expect(tudo('acrescenta [observações]', folha(ATESTADO))).toBe(`${ATESTADO}\n\nObservações: [observações].`);
  });
  it('não inventa texto nem oferece campo de outra profissão', () => {
    expect(ajusta('acrescenta uma cláusula de multa', folha(ATESTADO))).toMatchObject({ partes: [] });
    expect(ajusta('acrescenta o microchip', folha(ATESTADO)).partes).toEqual([]);
    expect(ajusta('acrescenta o microchip', folha(SAUDE, undefined, DO_ANIMAL)).partes).toHaveLength(1);
  });
});

describe('encurtar', () => {
  const LONGO = 'Atesto, para os devidos fins, que [nome do paciente] veio em [data].\n\nCom a finalidade de seguir o tratamento, necessita de repouso durante o período de [dias].';
  it('tira só o que não muda o sentido', () => {
    expect(tudo('deixa mais curto o último parágrafo', folha(LONGO))).toBe('Atesto, para os devidos fins, que [nome do paciente] veio em [data].\n\nPara seguir o tratamento, precisa de repouso por [dias].');
    expect(tudo('encurta', folha(LONGO))).toMatch(/^Atesto que \[nome do paciente\]/);
  });
  it('sem palavra sobrando, diz que não sabe', () => {
    const r = ajusta('deixa mais curto o último parágrafo', folha(ATESTADO));
    expect([r.partes.length, r.nao[0]]).toEqual([0, 'Não achei palavra sobrando aí. Encurtar mais mudaria o sentido: diga o que sai, como "tira o motivo".']);
  });
});

describe('o que ela não sabe', () => {
  it('não mexe em nada', () => {
    for (const x of ['deixa mais bonito', 'traduz para o inglês', 'não tira nada', 'troca tudo', 'tira', 'põe', 'melhora o texto', '???', 'troca paciente por ']) {
      const r = ajusta(x, folha(COM_CID));
      expect([x, r.partes]).toEqual([x, []]);
      expect(r.nao.length, x).toBeGreaterThan(0);
    }
    expect(ajusta('  ', folha(COM_CID))).toEqual({ partes: [], nao: [], notas: [] });
  });
});

describe('o que a norma pede', () => {
  const f = folha(SAUDE, NORMA);
  it('não sai, nem por outro caminho', () => {
    for (const x of ['tira as imunizações', 'tira o primeiro parágrafo', 'tira a data', 'tira a palavra animal', 'tira a última linha']) expect([x, ajusta(x, f)]).toEqual([x, { partes: [], notas: [], nao: ['Este trecho segue a Resolução CFMV 1321/2020 e não sai por frase.'] }]);
    const trocado = { ...f, texto: SAUDE.replace('animal', 'pet') };
    expect(ajusta('tira o primeiro parágrafo', trocado).partes).toEqual([]);
  });
  it('a data vai para o alto e a de antes fica', () => {
    expect(tudo('põe a data no alto', f)).toBe(`[data]\n\n${SAUDE}`);
  });
  it('a troca avisa, e o que a clínica pôs pode sair', () => {
    expect(ajusta('troca animal por paciente', f).partes[0]!.aviso).toContain('CFMV 1321/2020');
    const dela = folha(SAUDE.replace('\n\n[data]', '\n\nEstacionamento na rua de trás.\n\n[data]'), NORMA);
    expect(tudo('tira o estacionamento', dela)).toBe(SAUDE);
  });
});

describe('na folha', () => {
  it('dois pedidos numa frase, e cada parte se responde sozinha', () => {
    const { partes } = ajusta('tira o CID e põe a data no alto', folha(COM_CID));
    expect(partes.map((p) => [Boolean(p.entra), p.fim > p.ini])).toEqual([[true, false], [false, true]]);
    const r = aceita(COM_CID, partes, 0);
    expect(r.texto).toBe(`[data]\n\n${COM_CID}`);
    expect(r.texto.slice(r.partes[0]!.ini, r.partes[0]!.fim)).toBe('\n\nCID: [cid].');
  });
  it('dois pedidos no mesmo trecho não se atropelam', () => {
    expect(ajusta('tira o CID e troca CID por CID 10', folha(COM_CID)).nao[0]).toContain('mesmo trecho');
  });
  it('o desenho tem o texto todo, na ordem, com a nota embaixo da linha', () => {
    for (const x of ['tira o CID e põe a data no alto', 'troca clínica por casa', 'acrescenta que volta logo']) {
      const { partes } = ajusta(x, folha(COM_CID));
      for (let v = -1; v < partes.length; v++) {
        const d = desenha(COM_CID, partes, v);
        const t = d.map((p) => ('t' in p ? p.t : 'campo' in p ? `[${p.campo}]` : 'i' in p ? p.sai : '')).join('');
        expect(t.replace(/\n/g, '')).toBe(COM_CID.replace(/\n/g, ''));
        expect(d.filter((p) => 'nota' in p)).toHaveLength(v < 0 ? 0 : 1);
      }
    }
  });
  it('ao ajustar à mão, o campo do sistema não some por engano', () => {
    const p = ajusta('põe a data no alto', folha(ATESTADO)).partes[0]!;
    expect([confere(p, 'Em [data]\n\n'), confere(p, 'Hoje\n\n'), confere(p, 'Em [data\n\n')]).toEqual(['', 'Faltou [data], que se preenche sozinho.', 'Um campo ficou com o colchete aberto.']);
  });
  it('só mostra exemplo que funciona nesta folha', () => {
    for (const t of [ATESTADO, COM_CID, PE, SAUDE]) for (const x of exemplos(folha(t))) expect(ajusta(x, folha(t)).partes.length, x).toBeGreaterThan(0);
    expect(exemplos(folha(ATESTADO))).not.toContain('troca paciente por cliente');
  });
});
