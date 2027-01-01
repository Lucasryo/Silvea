/**
 * Oitenta frases de receita como se escrevem no consultório, com o que cada uma diz. Nenhuma pode ser lida errada calada: ou
 * o campo está certo, ou a tela pergunta. Frases inventadas, sem paciente.
 */
// n nome, d dose, v vezes, k dias, c contínuo, s se precisar, q quantidade, u unidade, tem: pedaço que não pode sumir. Ausente = a frase não diz.
export interface G { n: string; d?: number; v?: number; k?: number; c?: 1; s?: 1; q?: number; u?: string; tem?: string }
const um = (n: string, o: Partial<G> = {}): G => ({ n, ...o });
export const FRASES: [string, G[]][] = [
  // datas
  ['Prescrevo enalapril 10 mg 1 comprimido de 12 em 12 horas por 30 dias a partir de 04/02.', [um('enalapril', { d: 1, v: 2, k: 30, q: 60, u: 'comprimido', tem: '04/02' })]],
  ['Receito cefalexina 500 mg, 1 cápsula de 6/6h por 7 dias, iniciar 08/08', [um('cefalexina', { d: 1, v: 4, k: 7, q: 28, u: 'cápsula', tem: '08/08' })]],
  ['Metformina 850 mg 1 cp no almoço, uso contínuo, começar em 12/12', [um('metformina', { d: 1, v: 1, c: 1, q: 30, u: 'comprimido', tem: '12/12' })]],
  ['Fluconazol 150 mg 1 cápsula dose única dia 05/01', [um('fluconazol', { d: 1, v: 1, k: 1, q: 1, u: 'cápsula', tem: '05/01' })]],
  ['Prednisolona 20 mg 1 comprimido pela manhã até 10/01', [um('prednisolona', { d: 1, v: 1, u: 'comprimido', tem: '10/01' })]],
  ['Ciprofloxacino 500 mg 1 cp 12/12h por 7 dias (reavaliar em 12/01)', [um('ciprofloxacino', { d: 1, v: 2, k: 7, q: 14, u: 'comprimido' })]],
  ['Sinvastatina 20 mg 1 cp à noite por 60 dias, exame dia 03/03', [um('sinvastatina', { d: 1, v: 1, k: 60, q: 60, u: 'comprimido' })]],
  // pressão e exame
  ['Losartana 50 mg 1 cp 12/12h por 30 dias, PA 15/9 hoje', [um('losartana', { d: 1, v: 2, k: 30, q: 60, u: 'comprimido' })]],
  ['PA 12/8. Inicio anlodipino 5 mg 1 comprimido à noite, uso contínuo', [um('anlodipino', { d: 1, v: 1, c: 1, q: 30, u: 'comprimido' })]],
  ['Captopril 25 mg 1 comprimido sublingual se PA acima de 18/11, por 30 dias', [um('captopril', { d: 1, s: 1, k: 30, u: 'comprimido', tem: '18/11' })]],
  ['Hidroclorotiazida 25 mg 1 comprimido pela manhã por 30 dias, alvo 13/8', [um('hidroclorotiazida', { d: 1, v: 1, k: 30, q: 30, u: 'comprimido' })]],
  // frações
  ['Atenolol 50 mg 1/2 comprimido pela manhã por 30 dias', [um('atenolol', { d: 0.5, v: 1, k: 30, q: 15, u: 'comprimido' })]],
  ['Clonazepam 2 mg ½ cp à noite por 30 dias', [um('clonazepam', { d: 0.5, v: 1, k: 30, q: 15, u: 'comprimido' })]],
  ['Risperidona 1 mg 1/4 de comprimido 12/12h por 20 dias', [um('risperidona', { d: 0.25, v: 2, k: 20, q: 10, u: 'comprimido' })]],
  ['Carvedilol 6,25 mg 1 e 1/2 comprimido de 12 em 12 horas por 30 dias', [um('carvedilol', { d: 1.5, v: 2, k: 30, q: 90, u: 'comprimido' })]],
  ['Varfarina 5 mg 1/2 cp em dias alternados por 30 dias', [um('varfarina', { d: 0.5, v: 1, k: 30, u: 'comprimido', tem: 'alternados' })]],
  ['Espironolactona 25 mg 1/2 cp 1x ao dia por 30 dias', [um('espironolactona', { d: 0.5, v: 1, k: 30, q: 15, u: 'comprimido' })]],
  // composição
  ['Prescrevo amoxicilina com clavulanato 875/125 mg 1 comprimido de 12 em 12 horas por 10 dias', [um('amoxicilina com clavulanato', { d: 1, v: 2, k: 10, q: 20, u: 'comprimido' })]],
  ['Amoxi+clav 500/125 1cp 8/8h por 7 dias', [um('amoxi', { d: 1, v: 3, k: 7, q: 21, u: 'comprimido', tem: '' })]],
  ['Losartana + HCTZ 50/12,5 1 cp pela manhã, uso contínuo', [um('losartana', { d: 1, v: 1, c: 1, q: 30, u: 'comprimido' })]],
  ['Sulfametoxazol com trimetoprima 800/160 mg 1 comprimido 12/12h por 5 dias', [um('sulfametoxazol', { d: 1, v: 2, k: 5, q: 10, u: 'comprimido' })]],
  // peso
  ['Amoxicilina 50 mg/kg/dia, 6 ml de 8 em 8 horas por 10 dias', [um('amoxicilina', { d: 6, v: 3, k: 10, q: 180, u: 'ml' })]],
  ['Ibuprofeno 10 mg/kg/dose 8/8h por 3 dias', [um('ibuprofeno', { v: 3, k: 3, tem: 'kg' })]],
  ['Azitromicina 40 mg/ml, 10 mg/kg/dia, 5 ml 1x ao dia por 5 dias', [um('azitromicina', { d: 5, v: 1, k: 5, q: 25, u: 'ml' })]],
  ['Prednisolona 3 mg/ml 1 mg/kg/dia por 5 dias', [um('prednisolona', { k: 5, tem: 'kg' })]],
  ['Prednisona 40mg/dia por 5 dias', [um('prednisona', { v: 1, k: 5, tem: '40' })]],
  ['Levotiroxina 50mcg/dia em jejum, uso contínuo', [um('levotiroxina', { v: 1, c: 1, tem: 'jejum' })]],
  // grudado e curto
  ['Nimesulida 100 mg 1cp 12/12h por 3 dias', [um('nimesulida', { d: 1, v: 2, k: 3, q: 6, u: 'comprimido' })]],
  ['Cefadroxila 500 mg 1cap 12/12h 7 dias', [um('cefadroxila', { d: 1, v: 2, k: 7, q: 14, u: 'cápsula' })]],
  ['Loratadina 10 mg 1cp 1x/d por 10 dias', [um('loratadina', { d: 1, v: 1, k: 10, q: 10, u: 'comprimido' })]],
  ['Ciclobenzaprina 5 mg 1 cp 2x/d por 7d', [um('ciclobenzaprina', { d: 1, v: 2, k: 7, q: 14, u: 'comprimido' })]],
  ['Dipirona 500 mg 1cp 6/6h se dor ou febre por 5 dias', [um('dipirona', { d: 1, v: 4, s: 1, k: 5, q: 20, u: 'comprimido' })]],
  ['Albendazol 400 mg 1 comprimido dose única', [um('albendazol', { d: 1, v: 1, k: 1, q: 1, u: 'comprimido' })]],
  ['Ivermectina 6 mg 2 comprimidos em dose única, repetir em 15 dias', [um('ivermectina', { d: 2, u: 'comprimido', tem: 'repetir em 15 dias' })]],
  // horas
  ['Metformina 500 mg 1 comprimido às 8h e às 20h, uso contínuo', [um('metformina', { d: 1, v: 2, c: 1, q: 60, u: 'comprimido', tem: '20' })]],
  ['Gabapentina 300 mg 1 cápsula às 7h, 13h e 21h por 30 dias', [um('gabapentina', { d: 1, v: 3, k: 30, q: 90, u: 'cápsula', tem: '13' })]],
  ['Furosemida 40 mg 1 comprimido às 8h e às 14h por 30 dias', [um('furosemida', { d: 1, v: 2, k: 30, q: 60, u: 'comprimido', tem: '14' })]],
  ['Zolpidem 10 mg 1 comprimido às 22h por 20 dias', [um('zolpidem', { d: 1, v: 1, k: 20, q: 20, u: 'comprimido', tem: '22' })]],
  // faixa
  ['Paracetamol 500 mg 1-2 comprimidos de 6 em 6 horas se dor por 5 dias', [um('paracetamol', { v: 4, s: 1, k: 5, u: 'comprimido', tem: '2 comprimidos' })]],
  ['Tramadol 50 mg 1 a 2 cápsulas a cada 8 horas por 5 dias', [um('tramadol', { v: 3, k: 5, u: 'cápsula', tem: '1 a 2' })]],
  ['Dipirona 500 mg 1 comprimido a cada 4 a 6 horas se dor por 3 dias', [um('dipirona', { d: 1, s: 1, k: 3, u: 'comprimido', tem: '4 a 6' })]],
  ['Simeticona 75 mg/ml 20 a 30 gotas 3x ao dia por 10 dias', [um('simeticona', { v: 3, k: 10, u: 'gota', tem: '20 a 30' })]],
  ['Salbutamol 100 mcg 2 jatos de 4/6h se falta de ar por 7 dias', [um('salbutamol', { d: 2, s: 1, k: 7, u: 'jato', tem: '4/6' })]],
  // esquema
  ['Prednisona 20 mg 2 comprimidos pela manhã por 5 dias, depois 1 comprimido por 5 dias', [um('prednisona', { u: 'comprimido', k: 5, v: 1, tem: 'depois 1 comprimido por 5 dias' })]],
  ['Losartana 50 mg 1 comprimido de manhã e meio comprimido à noite por 30 dias', [um('losartana', { d: 1, v: 2, k: 30, q: 45, u: 'comprimido' })]],
  ['Quetiapina 25 mg 1/2 cp de manhã e 1 cp à noite por 30 dias', [um('quetiapina', { v: 2, k: 30, q: 45, u: 'comprimido' })]],
  ['Topiramato 25 mg 1 cp à noite por 7 dias e aumentar para 1 cp 12/12h', [um('topiramato', { u: 'comprimido', tem: 'aumentar para' })]],
  // semana
  ['Alendronato 70 mg 1 comprimido 1x por semana em jejum por 12 semanas', [um('alendronato', { d: 1, v: 1, k: 84, u: 'comprimido', tem: 'semana' })]],
  ['Vitamina D 50.000 UI 1 cápsula 1x/sem por 8 semanas', [um('vitamina d', { d: 1, v: 1, k: 56, u: 'cápsula' })]],
  ['Metotrexato 2,5 mg 4 comprimidos uma vez por semana, às sextas, uso contínuo', [um('metotrexato', { d: 4, v: 1, c: 1, u: 'comprimido', tem: 'sextas' })]],
  // unidade
  ['Aerolin spray 2 jatos 6/6h por 5 dias', [um('aerolin', { d: 2, v: 4, k: 5, q: 40, u: 'jato' })]],
  ['Enoxaparina 40 mg 1 ampola SC 1x ao dia por 10 dias', [um('enoxaparina', { d: 1, v: 1, k: 10, q: 10, u: 'ampola' })]],
  ['Insulina NPH 10 UI SC antes do café, uso contínuo', [um('insulina', { d: 10, v: 1, c: 1, q: 300, u: 'unidade' })]],
  ['Insulina NPH 12 UI pela manhã e insulina regular 4 UI antes do almoço, uso contínuo', [um('insulina nph', { d: 12, v: 1, u: 'unidade' }), um('insulina regular', { d: 4, v: 1, c: 1, q: 120, u: 'unidade' })]],
  ['Lacrifilm 1 gota em cada olho 4x ao dia por 30 dias', [um('lacrifilm', { d: 1, v: 4, k: 30, u: 'gota', tem: 'cada olho' })]],
  ['Nebacetin aplicar 2x ao dia por 7 dias', [um('nebacetin', { v: 2, k: 7, u: 'aplicação' })]],
  ['Avamys 2 jatos em cada narina 1x ao dia por 30 dias', [um('avamys', { d: 2, v: 1, k: 30, u: 'jato', tem: 'cada narina' })]],
  ['Noripurum 1 ampola EV 1x por semana por 4 semanas', [um('noripurum', { d: 1, v: 1, k: 28, u: 'ampola' })]],
  ['Xarope guaco 8/8h por 7 dias', [um('guaco', { v: 3, k: 7 })]],
  // verbos
  ['Deixo receita de sertralina 50 mg 1 comprimido pela manhã por 30 dias', [um('sertralina', { d: 1, v: 1, k: 30, q: 30, u: 'comprimido' })]],
  ['Receitado fluoxetina 20 mg 1 cápsula de manhã, uso contínuo', [um('fluoxetina', { d: 1, v: 1, c: 1, q: 30, u: 'cápsula' })]],
  ['Aumento escitalopram para 15 mg, 1 comprimido de manhã por 30 dias', [um('escitalopram', { d: 1, v: 1, k: 30, q: 30, tem: '15' })]],
  ['Dou amoxicilina 500 mg 1 cápsula 8/8h por 7 dias', [um('amoxicilina', { d: 1, v: 3, k: 7, q: 21, u: 'cápsula' })]],
  ['Vou passar naproxeno 500 mg 1 comprimido 12/12h por 5 dias', [um('naproxeno', { d: 1, v: 2, k: 5, q: 10, u: 'comprimido' })]],
  ['Faço dipirona 1 g 1 comprimido agora e libero ibuprofeno 600 mg 1 comprimido 8/8h por 3 dias', [um('dipirona', { d: 1, u: 'comprimido' }), um('ibuprofeno', { d: 1, v: 3, k: 3, q: 9, u: 'comprimido' })]],
  ['Oriento usar pantoprazol 40 mg 1 comprimido em jejum por 30 dias', [um('pantoprazol', { d: 1, v: 1, k: 30, q: 30, u: 'comprimido' })]],
  ['Ajusto a dose de levotiroxina para 75 mcg 1 comprimido em jejum, uso contínuo', [um('levotiroxina', { d: 1, v: 1, c: 1, q: 30, u: 'comprimido', tem: '' })]],
  // listas
  ['Receita: Amoxi+clav 875/125 1cp 12/12h 7 dias\nDipirona 500 mg 1 comprimido 6/6h se dor por 3 dias', [um('amoxi', { d: 1, v: 2, k: 7, q: 14, u: 'comprimido' }), um('dipirona', { d: 1, v: 4, s: 1, k: 3, q: 12, u: 'comprimido' })]],
  ['Prescrevo prednisona 20 mg 1 comprimido de manhã por 5 dias; salbutamol 2 jatos 6/6h; nebacetin 3x ao dia', [um('prednisona', { d: 1, v: 1, k: 5, q: 5, u: 'comprimido' }), um('salbutamol', { d: 2, v: 4, u: 'jato' }), um('nebacetin', { v: 3 })]],
  ['Prescrevo:\nAlopurinol 300 1x dia\nColchicina 0,5 mg 1 cp 12/12h por 7 dias', [um('alopurinol', { v: 1 }), um('colchicina', { d: 1, v: 2, k: 7, q: 14, u: 'comprimido' })]],
  ['Conduta:\n- omeprazol 20 mg 1 cápsula em jejum por 30 dias\n- vitamina D 50.000 1 cp por semana', [um('omeprazol', { d: 1, v: 1, k: 30, q: 30, u: 'cápsula' }), um('vitamina d', { d: 1, v: 1, tem: 'semana' })]],
  ['Amoxicilina 500 mg\n1 cápsula de 8 em 8 horas por 7 dias', [um('amoxicilina', { d: 1, v: 3, k: 7, q: 21, u: 'cápsula' })]],
  ['1) Losartana 50 mg 1cp 2x/d\n2) Hidroclorotiazida 25 mg 1cp pela manhã', [um('losartana', { d: 1, v: 2, u: 'comprimido' }), um('hidroclorotiazida', { d: 1, v: 1, u: 'comprimido' })]],
  // não é para tomar
  ['Nega uso de dipirona. Alergia a penicilina.', []],
  ['Em uso de losartana 50 mg 1x ao dia, PA 13/8.', []],
  ['Suspendo captopril 25 mg e solicito hemograma para 05/01', []],
  ['Retorno em 15 dias, dia 20/01. Glicemia 110/126.', []],
  // dose improvável e outros
  ['Paracetamol 750 mg 1 comprimido a cada 1 hora por 2 dias', [um('paracetamol', { d: 1, v: 24, k: 2, q: 48, u: 'comprimido' })]],
  ['Ranitidina 150 mg tomar 1 comprimido 12/12h com 200 ml de água por 14 dias', [um('ranitidina', { d: 1, v: 2, k: 14, q: 28, u: 'comprimido' })]],
  ['Cloridrato de ondansetrona 4 mg 1 comprimido se enjoo, máximo 3 por dia, por 2 dias', [um('ondansetrona', { d: 1, s: 1, k: 2, u: 'comprimido', tem: '3 por dia' })]],
];
