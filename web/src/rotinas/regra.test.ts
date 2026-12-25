import { expect, test } from 'vitest';
import { altura, cabeNivel, diasEntre, dizExagero, emOrdem, lacunas, limpa, maisUm, pedacos, quandoDoPasso, quemRecebe, relogio, resumoDaProva, tempo, type Freios, type Passo, type Pronta, type Prova } from './regra';

const f: Freios = { semana: 3, dia: 60, de: 480, ate: 1080 };
const g = { lado: 'antes', de_casa: false, escolhas: { horas: [], min: [{ min: -30, texto: '' }, { min: -180, texto: '' }] } } as unknown as Pronta;

test('o passo fala como gente', () => {
  expect([relogio(960), relogio(570)]).toEqual(['16h', '9h30']);
  expect([tempo(90), tempo(60), tempo(4320), tempo(1)]).toEqual(['1 hora e 30 minutos', '1 hora', '3 dias', '1 minuto']);
  expect([{ dias: -1 }, { dias: 3 }, { min: -180 }, { min: 65 }].map((p) => quandoDoPasso(p as Passo))).toEqual(['no dia anterior', '3 dias depois', '3 horas antes', '1 hora e 5 minutos depois']);
  expect(quemRecebe({ fazer: 'mensagem' }, 'tutor')).toBe('uma mensagem para o tutor');
  expect(quemRecebe({ fazer: 'tarefa', para: 'gerencia' }, 'tutor')).toBe('uma tarefa para a gerência');
});
test('mais um passo cai num tempo livre e o que vai para o servidor vai limpo', () => {
  const l: Passo[] = [{ n: 0, dias: -1, hora: 960, fazer: 'mensagem' }];
  const novo = maisUm(g, l);
  expect(emOrdem([...l, novo]).at(-1)).toEqual(novo);
  expect(limpa([{ dias: 1, hora: 600, fazer: 'mensagem', texto: '', para: 'quem' }])).toEqual([{ dias: 1, hora: 600, fazer: 'mensagem' }]);
  expect(limpa([{ n: 2, min: 5, fazer: 'tarefa' }])).toEqual([{ n: 2, min: 5, fazer: 'tarefa', para: 'recepcao' }]);
});
test('a noite fica espremida e nada sai do desenho', () => {
  expect([altura(0, f), altura(480, f), altura(1080, f), altura(1440, f)]).toEqual([0, 0.13, 0.87, 1]);
  for (let m = 0, antes = -1; m <= 1440; m += 30) {
    expect(altura(m, f)).toBeGreaterThan(antes);
    antes = altura(m, f);
  }
  expect(diasEntre('2026-12-30', '2027-01-02')).toEqual(['2026-12-30', '2026-12-31', '2027-01-01', '2027-01-02']);
});
test('a frase acende só onde entendeu, mesmo com acento', () => {
  const t = 'avise quem não confirmou até as 16h';
  expect(pedacos(t, [{ de: 28, ate: 34, o_que: 'quando' }, { de: 11, ate: 24, o_que: 'o_que' }]).map((x) => x.t).join('')).toBe(t);
  expect(pedacos(t, [{ de: 11, ate: 24, o_que: 'o_que' }])[1]).toEqual({ t: 'não confirmou', o_que: 'o_que' });
  expect(pedacos('oi', [{ de: 0, ate: 9, o_que: 'quando' }])).toEqual([{ t: 'oi' }]);
});
test('a lacuna vira palavra', () => {
  expect(lacunas('Olá, {nome}. A {ato}{de} é da {clinica}.', { ato: 'consulta', clinica: 'Lumiar' }).map((x) => x.t).join('')).toBe('Olá, nome. A consulta é da Lumiar.');
  expect(lacunas('{nome}', {})).toEqual([{ t: 'nome', vazio: true }]);
});
test('a prova vira frase', () => {
  const p = { dias: 30, mensagens: 142, pessoas: 88, tarefas: 1, segurou: 0 } as Prova;
  expect(resumoDaProva(p, 'paciente', 'pacientes')).toBe('Nos últimos 30 dias, seriam 142 mensagens para 88 pacientes e 1 tarefa para a equipe.');
  expect(resumoDaProva({ ...p, mensagens: 0, tarefas: 0 }, 'paciente', 'pacientes')).toBe('Nos últimos 30 dias, ninguém cairia nesta rotina.');
  expect(dizExagero({ nome: 'Nair Coelho', seriam: 4, em_dias: 3, recebe: 3, horas: [] })).toBe('Nair Coelho teria recebido 4 mensagens em 3 dias. Com os freios, recebe 3.');
  expect([cabeNivel('sozinha', 'prepara'), cabeNivel('mostra', 'prepara')]).toEqual([false, true]);
});
