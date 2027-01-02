<script lang="ts">
  import { Vivo } from '../areas/atendimento/vivo.svelte';
  import { pendentes } from '../areas/pendente.svelte';
  import type { ParteId } from '../areas/sistemas';
  import { legenda } from '../areas/legenda.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { quemSao } from '../agenda/quem.svelte';
  import type Corpo from '../corpo/Corpo.svelte';
  import { dizMarca, ESTADOS, mesmoLugar, nomeDaMarca, orgaoDe, textoDaForca } from '../corpo/dados';
  import { ErroApi, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { Leitura } from '../nucleo/leitura.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import type { Mudou } from '../nucleo/aovivo';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { estaEscrita, naoConheco, naoTem, registraAlergia, semAlergia, semRepetir } from './alergia';
  import { comeca } from './comeca.svelte';
  import { doOutro, lembra } from './ditas';
  import { passos as desfaz } from '../desfazer/passos.svelte';
  import { alta, diaCheio, diaLongo, duracao, horaDe, idadeDe, partes, semDomingo, somaDias } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import { dizAjuda, dizCurto } from '../ia/ajuda';
  import { ia } from '../ia/pede.svelte';
  import { videoAqui } from '../video/aqui.svelte';
  import { semTitulos } from '../ia/rascunho';
  import type { OGravador } from '../ia/gravador.svelte';
  import type { Atendimento, Frase, Compromisso, DocumentoCurto, ItemReceita, ModeloDocumento, RespostasDele } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Escrita from './Escrita.svelte';
  import { blocos, faltas, jaEsta, juntaParte, lacunas, type Achado, type Falta } from './evolucao';
  import { Ficha } from './ficha.svelte';
  import { ficouPorFazer } from './depois';
  import { criaPapel, daConsulta, modelosDeQuemAtende, papeisDeHoje, preparado, tipoDoPapel, viraPapel } from './documento';
  import { alergiaContada, atendimento, consultasDe, leAnterior, respostasDe } from './linha';
  import { proximoDe } from './fila';
  import { porQueNaoAssinou } from './caneta';
  import { frasesDe } from './prontas';
  import { daVolta } from './retorno';
  import { temVoz, voz } from './voz.svelte';

  /** `onoutra`: a consulta mudou de pessoa. A tela inteira nasce de novo, para não sobrar nada da anterior. */
  const { a, onoutra }: { a: Atendimento; onoutra: () => Promise<void> } = $props();
  // svelte-ignore state_referenced_locally
  const f = new Ficha(a);
  const p = $derived(f.dados.paciente);
  const nome = $derived(p.nome_social ?? p.nome);
  const aberta = $derived(f.dados.situacao === 'aberto');

  let escrita = $state<Escrita>();
  let corpo = $state<Pick<Corpo, 'abreMarca' | 'novaEm' | 'escolheLado' | 'abreOrgao'>>();
  let Corpo3d = $state.raw<typeof Corpo | null>(null);
  /** A consulta desta profissão: o que ela tem dentro vem de `areas/sistemas.ts`. */
  const sis = sessao.sistema;
  const partesDela = sis.partes.filter((x) => !x.modulo || (sessao.tem(x.modulo) && sessao.pode('VerProntuario')));
  // svelte-ignore state_referenced_locally
  const vivo = new Vivo(a.paciente.id, a.id, partesDela);
  $effect(() => void (vivo.receitas = f.dados.receitas));
  /** A parte aberta mora no endereço: recarregar e voltar caem no mesmo lugar. */
  const parte = $derived(partesDela.find((x) => x.id === rota.pedacos[2]) ?? partesDela[0]!);
  const noTexto = $derived(parte.id === 'texto');
  /** Sem corpo, animal, medidas nem boca para pôr ao lado, o texto usa a largura toda. */
  const temLado = sis.corpo || pal.bicho || partesDela.some((x) => x.fichas || x.id === 'boca');
  /** Parte já aberta continua viva por baixo: ninguém perde o que preencheu porque foi olhar outra. */
  let abertas = $state<ParteId[]>([]);
  $effect(() => {
    const q = parte.id;
    untrack(() => void (abertas.includes(q) || q === 'texto' || abertas.push(q)));
  });
  const vaiParte = (q: ParteId): void => rota.vai(q === 'texto' ? `/atendimento/${a.id}` : `/atendimento/${a.id}/${q}`, true);
  /** Devolve a volta: tira só o que entrou, mesmo que a pessoa já tenha escrito mais. Sem volta, o bloco já estava lá. */
  const poeNoTexto = (t: string): (() => void) | undefined => {
    if (jaEsta(f.texto, t)) return void avisos.mostra('Isto já está na evolução.');
    f.escreve(f.texto.trim() ? `${f.texto.trimEnd()}\n\n${t}` : t);
    return () => {
      const i = f.texto.lastIndexOf(t);
      if (i >= 0) f.escreve(`${f.texto.slice(0, i).trimEnd()}${f.texto.slice(i + t.length)}`);
    };
  };
  /** Quem pede o texto precisa do texto à vista: numa parte larga ele está guardado. */
  function noTextoFaz(q: () => void): void {
    if (!parte.largo) return q();
    vaiParte('texto');
    setTimeout(q, 60);
  }
  /** O vídeo mora ao lado do texto. Sem o módulo, nada disto baixa. */
  // svelte-ignore state_referenced_locally
  const comVideo = Boolean(a.compromisso_id) && sessao.tem('telemedicina');
  let temVideo = $state(false);
  let querVideo = $state(false);
  let mediu = $state(0);
  let corpoFalhou = $state(false);
  let frases = $state.raw<Frase[]>([]);
  /** A história só diz "Primeira vez aqui" depois de lida. Enquanto não chega, ou se a leitura falha, a tela diz isso. */
  // svelte-ignore state_referenced_locally
  const historia = new Leitura(() => consultasDe(a.paciente.id, a.id));
  const passos = $derived(historia.valor ?? []);
  const anterior = new Leitura<Atendimento | null>(() => (passos[0] ? leAnterior(passos[0]) : Promise.resolve(null)));
  const ultima = $derived(anterior.valor ?? null);
  /** O que a pessoa respondeu no celular. Sem consulta marcada ou sem resposta, o cartão nem aparece. */
  // svelte-ignore state_referenced_locally
  const respostas = new Leitura<RespostasDele | null>(() => (a.compromisso_id ? respostasDe(a.compromisso_id) : Promise.resolve(null)));
  const contou = $derived(respostas.valor ?? null);
  const leituras = [historia, anterior, respostas];
  /** O que já foi resolvido na margem continua resolvido quando a pessoa vai à receita ou ao atestado e volta. */
  // svelte-ignore state_referenced_locally
  const margem = daConsulta(a.id);
  let ignorados = $state<string[]>(margem.ignorados);
  let feitos = $state<string[]>(margem.feitos);
  let volta = $state(margem.volta);
  $effect(() => void Object.assign(margem, { ignorados: [...ignorados], feitos: [...feitos], volta }));
  type Aberto =
    | { q: 'alergia'; sub?: string; de: Origem }
    | { q: 'material'; de: Origem }
    | { q: 'retorno'; a: Achado | null; dias: number | null; de: Origem }
    | { q: 'medidas'; ficha?: string; de: Origem }
    | { q: 'modelos' | 'vacinas' | 'frases' | 'ultima' | 'contou' | 'encerrar' | 'falta' | 'adendo'; de: Origem }
    | { q: 'documento' | 'engano' | 'ajuda'; de: Origem }
    | { q: 'ouvir'; de: Origem }
    | { q: 'organiza'; gravacao?: string; de?: Origem }
    | { q: 'papel'; de: Origem }
    | { q: 'papeis'; folhas: { nome: string; caminho: string }[]; de: Origem | undefined }
    | { q: 'conta'; id: string; de: Origem }
    | { q: 'conflito' };
  let pop = $state.raw<Aberto | null>(null);
  const fecha = (): void => void (pop = null);

  const prescreve = sessao.pode('Prescrever');
  let papeis = $state.raw<DocumentoCurto[]>([]);
  // svelte-ignore state_referenced_locally
  const minhaFolha = a.profissional.id === sessao.eu?.usuario.profissional_id;
  /** Os de hoje e, depois de encerrar, também os do dia da consulta: é o que diz se o atestado escrito já saiu. */
  const lerPapeis = (): void => void (minhaFolha && prescreve && Promise.all([...new Set([sessao.hoje, a.situacao === 'aberto' ? sessao.hoje : partes(a.comecou_em, sessao.fuso).dia])].map((d) => papeisDeHoje(a.paciente.id, d))).then((l) => (papeis = l.flat()), () => {}));
  /** Ler a frase de tomar pesa: desce depois da folha. */
  let como = $state.raw<typeof import('../receita/frase').fraseDe>();
  let comForma = $state.raw<typeof import('../receita/frase').comForma>();
  void import('../receita/frase').then((m) => ((como = m.fraseDe), (comForma = m.comForma)), () => {});
  let indo = $state(false);
  async function atende(c: Compromisso): Promise<void> {
    indo = true;
    await comeca.abre({ compromisso_id: c.id });
    indo = false;
  }
  const lerFrases = (): Promise<void> => le<{ itens: Frase[] }>('/frases').then((r) => void (frases = r.itens));
  function buscaCorpo(): void {
    corpoFalhou = false;
    import('../corpo/Corpo.svelte').then((m) => (Corpo3d = m.default), () => (corpoFalhou = true));
  }
  /** A IA só aparece onde a clínica ligou e este servidor tem. O que ela usa vem depois da folha. */
  const organiza = $derived(f.minha && sessao.tem('ia_escrita') && ia.pronta);
  let ouvido = $state.raw<OGravador | null>(null);
  /** A conversa ouvida antes, para quem fechou a tela no meio ou quer rever. */
  let conversa = $state('');
  const escuta = $derived(organiza && sessao.tem('consulta_falada') && ia.s?.ouvido && ouvido);
  $effect(() => {
    if (escuta && ouvido?.pronta?.atendimento === a.id) {
      conversa = ouvido.pronta.id;
      pop = { q: 'organiza', gravacao: conversa };
      ouvido.pronta = null;
    }
  });
  onMount(() => {
    // Desce depois da tela, e fica: a internet pode cair antes de encerrar.
    if (f.minha && aberta) import('./Encerra.svelte').catch(() => {});
    if (f.minha && sessao.tem('ia_escrita')) {
      ia.busca().catch(() => {});
      if (sessao.tem('consulta_falada')) {
        import('../ia/gravador.svelte').then((m) => (ouvido = m.gravador), () => {});
        le<{ id: string; pedacos: unknown[] } | null>(`/atendimentos/${a.id}/gravacoes`).then((c) => (conversa = c?.pedacos.length ? c.id : ''), () => {});
      }
    }
    if (f.minha) {
      lerFrases().catch(() => {});
      // No dedo, o foco abriria o teclado por cima da história dela.
      if (noTexto && matchMedia('(hover: hover)').matches) escrita?.entra();
    }
    // Com os nomes de remédio ou sem eles: o que tem dose se lê do mesmo jeito. Quem atendeu também vê depois de encerrar.
    if (minhaFolha) import('./le').then(async (m) => { await m.prontos().catch(() => {}); leitor = m; }, () => {});
    if (minhaFolha && !aberta) void quemSao.busca(p.id);
    void respostas.le();
    lerPapeis();
    void historia.le();
    // O corpo vem depois da folha: escrever não espera o modelo.
    const t = setTimeout(() => {
      // Só quem aponta onde dói tem o corpo ao lado. Nas outras, o lado é das medidas no tempo.
      if (sis.corpo) buscaCorpo();
    }, 60);
    // A internet pode cair no meio da consulta: o que protege a pessoa já está aqui.
    const cedo = setTimeout(() => { void import('./PopAlergia.svelte').catch(() => {}); void import('../areas/ficha/PopFicha.svelte').catch(() => {}); }, 1500);
    if (f.recuperou && !f.outro) avisos.mostra('Seu texto que não tinha subido voltou');
    // Quem escreve já sabe o que mudou; quem só lê vê chegar.
    const rele = (): void => void (f.minha || f.pendente || f.recarrega().catch(() => {}));
    // O exame saiu do aparelho com a pessoa ainda na sala: quem escreve fica sabendo sem sair do texto.
    const chegouImagem = (d: unknown): void => {
      const m = d as Mudou;
      if (m.tipo !== 'imagem' || m.id !== p.id || !partesDela.some((x) => x.id === 'imagens')) return;
      vivo.le('imagens');
      if (parte.id !== 'imagens') void import('../imagens/chegou').then((q) => q.confere(p.id, (e) => rota.vai(`/atendimento/${a.id}/imagens?estudo=${e}`, true))).catch(() => {});
    };
    const soltas = [aoVivo.ouve('atendimento', (d) => (d as { id: string }).id === a.id && rele()), aoVivo.ouve('recarregue', () => { rele(); vivo.tudo(); }), aoVivo.ouve('mudou', chegouImagem)];
    vivo.tudo();
    return () => {
      clearTimeout(t);
      clearTimeout(cedo);
      for (const s of soltas) s();
      for (const l of leituras) l.larga();
      vivo.contas?.larga();
      f.larga();
    };
  });
  $effect(() => {
    if (passos[0]) untrack(() => void anterior.le());
  });
  $effect(() => {
    if (f.outro) pop = { q: 'conflito' };
  });

  /** Quem lê o texto desce depois da folha: escrever não espera. */
  let leitor = $state.raw<typeof import('./le') | null>(null);
  const achados = $derived((leitor?.entende(f.texto, f.marcas.map((m) => `${m.regiao} ${m.lado ?? ''}`), f.dados.alergias.map((x) => x.substancia)) ?? []).filter((x) => x.tipo !== 'alergia' || !doOutro(p.id, x.texto)));
  /** A alergia escrita e fora da ficha: enquanto ela está no texto, a tela não oferece dizer que não tem. */
  const naoRegistrada = $derived(f.minha ? (achados.find((x) => x.tipo === 'alergia')?.texto ?? '') : '');
  /** "Não é da Nair" ficou guardado na consulta: a tela aberta de novo não pergunta outra vez. */
  const temDita = $derived(Boolean(naoRegistrada));
  $effect(() => void (temDita && lembra(p.id, a.id)));
  const assinadas = $derived(f.dados.receitas.filter((r) => r.situacao === 'assinada').map((r) => r.id));
  const papelDe = (x: Achado): DocumentoCurto | undefined => papeis.find((d) => d.tipo === tipoDoPapel(x));
  const doDia = (q: string): string => partes(q, sessao.fuso).dia;
  const porFazerAqui = $derived(!aberta && minhaFolha && prescreve && !f.dados.enganado_em && doDia(f.dados.comecou_em) >= somaDias(sessao.hoje, -30));
  /** O item da receita que nasceu deste nome. A margem mostra o que o papel leva, com a apresentação. */
  const itemDe = (x: Achado): ItemReceita | undefined => f.dados.receitas.filter((r) => r.situacao !== 'cancelada').flatMap((r) => r.itens).find((i) => i.nome.toLowerCase().startsWith(x.texto.toLowerCase().split(' ')[0]!));
  /** Vai para a margem o que a pessoa pode fazer daqui. O resto continua no texto. */
  const naMargem = $derived(
    f.minha || porFazerAqui
      ? achados
          .filter((x) => !ignorados.includes(x.chave) && (sis.receita || x.tipo !== 'receita') && (sis.corpo || x.tipo !== 'corpo') && (prescreve || (x.tipo !== 'receita' && !viraPapel(x))))
          .map((x) => ({ ...x, feito: feitos.includes(x.chave) || (x.tipo === 'retorno' && feitos.some((q) => q.startsWith('retorno'))) || (viraPapel(x) && papelDe(x) !== undefined && papelDe(x)!.situacao !== 'rascunho') || (x.tipo === 'receita' && Boolean(itemDe(x))), sub: x.tipo === 'retorno' ? alta(diaLongo(volta || semDomingo(somaDias(sessao.hoje, x.dias!)))) : viraPapel(x) && papelDe(x)?.situacao === 'rascunho' ? (aberta ? 'Sai assinado no fim' : 'Começado, falta emitir') : (x.tipo === 'receita' && itemDe(x) && comForma?.(itemDe(x)!)) || x.texto }))
      : [],
  );
  /** O que se escreveu e não se fez continua aqui depois de encerrar, só para quem atendeu, por um mês. */
  const porFazer = $derived(porFazerAqui ? ficouPorFazer(naMargem, f.texto, viraPapel, () => Boolean(quemSao.de(p.id)?.proximos.some((c) => c.profissional_id === a.profissional.id && c.inicio > f.dados.comecou_em && c.id !== a.compromisso_id))) : []);
  /** A conta nasce da frase: o número escrito já traz o resultado para a margem. */
  const contas = $derived(f.minha ? vivo.contas : null);
  const numerosDitos = $derived(contas?.leTexto(f.texto) ?? []);
  $effect(() => {
    const c = contas, l = numerosDitos;
    untrack(() => c?.doTexto(l));
  });
  const notas = $derived(contas?.naMargem(naMargem, numerosDitos, f.texto, ignorados) ?? naMargem);
  /** Ficha preenchida e não guardada segura o encerramento: depois dele, ela não entra mais. */
  const soltas = $derived(f.minha ? pendentes.de(a.id) : []);
  const falta = $derived(faltas(f.texto, naMargem.filter((x) => !x.feito && !preparado(x, papelDe(x), aberta)), prescreve ? 0 : f.dados.receitas.filter((r) => r.situacao === 'rascunho').length, sis.cuidado ? 'Prescrição' : 'Receita', soltas, sis.id === 'medica' && f.dados.ajuda_ia.length > 0 && !f.dados.ajuda_ia_contada_em));
  /** Tratamento andando em que esta sessão ainda não entrou: encerrar pergunta se conta. */
  const porContar = $derived((vivo.trat ?? []).filter((t) => t.situacao === 'andando' && t.feitas < t.total && !t.sessoes.some((x) => x.atendimento_id === a.id)));
  const nLacunas = $derived(lacunas(f.texto).length);
  const lido = $derived(blocos(f.texto));
  const dita = temVoz && sessao.tem('ditado');
  /** Ouvindo, a barra é só do ditado: menos coisa na tela, e nada para tocar sem querer. */
  const livre = $derived(voz.estado === 'parado' || voz.estado === 'abrindo');
  const idadeDela = $derived(idadeDe(p, sessao.hoje));
  const minutos = $derived(Math.max(0, Math.floor((sessao.agora - Date.parse(f.dados.comecou_em)) / 60_000)));
  /** Do animal: a espécie e de quem ele é. Vazio para gente. */
  const bicho = $derived(legenda.dono.has(p.id) ? alta(legenda.dono.get(p.id)!) : '');
  const sub = $derived(
    aberta
      ? [bicho, idadeDela, `${f.minha ? pal.Ato : `Com ${f.dados.profissional.nome}`} ${doDia(f.dados.comecou_em) === sessao.hoje ? `desde as ${horaDe(f.dados.comecou_em, sessao.fuso)}` : `de ${diaCheio(doDia(f.dados.comecou_em))}`}`].filter(Boolean).join('. ')
      : [bicho, idadeDela, `${doDia(f.dados.comecou_em) === sessao.hoje ? 'Atendimento de hoje' : `Atendimento de ${diaCheio(doDia(f.dados.comecou_em))}`}, com ${f.dados.profissional.nome}`].filter(Boolean).join('. '),
  );
  const salvo = $derived(
    { salvo: `Salvo às ${horaDe(f.salvoEm, sessao.fuso)}`, salvando: 'Salvando', sem_conexao: 'Sem conexão. Guardado neste computador', conflito: 'O texto mudou em outro lugar', recusado: f.recusa || 'Não foi salvo' }[f.estado],
  );
  /** Remédios das receitas assinadas da última vez: o que ela já toma. */
  const contada = $derived(alergiaContada(f.dados.alergias_contadas, f.dados.alergias));
  /** Escrita em outro texto da pessoa, e fora da ficha. */
  const antiga = $derived(semRepetir(f.dados.alergias_escritas, [naoRegistrada ?? ''])[0]);
  const remedios = $derived((ultima?.receitas ?? []).filter((r) => r.situacao === 'assinada').flatMap((r) => r.itens).slice(0, 2));

  function age(x: Achado, de: Origem): void {
    if (x.tipo === 'conta') return void (pop = { q: 'conta', id: x.texto, de });
    if (x.tipo === 'corpo') return x.semLado ? corpo?.escolheLado(x.regiao!, de) : corpo?.novaEm(x.regiao!, x.lado ?? null);
    if (x.tipo === 'alergia') return void (pop = { q: 'alergia', sub: x.texto, de });
    if (x.tipo === 'retorno') return void (pop = { q: 'retorno', a: x, dias: x.dias ?? null, de });
    if (x.tipo === 'receita') return void vaiReceita();
    // A frase já disse qual papel é: abre a folha com ela respondida, ou a que já estava começada.
    const ja = papelDe(x);
    if (ja) return rota.vai(`/documentos/${ja.id}`);
    modelosDeQuemAtende().then((l) => {
      const m = l.find((q) => q.tipo === tipoDoPapel(x));
      if (m) return fazPapel(m, x);
      pop = { q: 'documento', de };
    }).catch((e: unknown) => avisos.ruim(recado(e)));
  }
  /** Tudo o que saiu assinado desta consulta, numa janela só, para imprimir. */
  async function verPapeis(de: Origem | undefined): Promise<void> {
    try {
      const folhas = await (await import('./saida')).folhasDaConsulta(f.dados);
      if (folhas.length) pop = { q: 'papeis', folhas, de };
      else if (de) avisos.mostra('Nenhum papel assinado nesta consulta');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  async function fazPapel(m: ModeloDocumento, x: Achado | null): Promise<void> {
    await f.guardaTudo();
    const d = await criaPapel(a.id, p.id, m, x);
    rota.vai(`/documentos/${d.id}`);
  }
  // A arcada e outras telas sabem de qual consulta a pessoa saiu, e devolvem para ela.
  $effect(() => void (pedidos.consulta = f.minha ? { id: a.id, paciente: a.paciente.id } : null));
  // Voltar um passo pode levar a consulta para outra pessoa, reabrir o que foi encerrado ou desfazer a própria consulta.
  desfaz.aoPassar(() => {
    lerPapeis();
    atendimento(a.id).then(async (x) => {
      if (x.paciente.id !== a.paciente.id) await onoutra();
      // Alergia e receita desfeitas não mudam a versão da consulta: lê de novo mesmo com ela igual.
      else await f.recarrega();
    }).catch((e: unknown) => void (e instanceof ErroApi && e.status === 404 && rota.vai('/atendimento', true)));
  });
  /** A receita mora na consulta onde a profissão tem essa parte; nas outras, abre a tela dela. */
  const receitaAqui = partesDela.find((x) => x.id === 'remedios' || x.id === 'cuidado')?.id;
  async function vaiReceita(): Promise<void> {
    await f.guardaTudo();
    if (receitaAqui) return vaiParte(receitaAqui);
    const ja = f.dados.receitas.find((r) => r.situacao === 'rascunho');
    if (ja) return rota.vai(`/receita/${ja.id}`);
    // Os remédios escritos na folha já entram como itens, para conferir lá.
    pedidos.receita = { paciente: { id: p.id, nome }, atendimento_id: a.id, texto: f.texto, ja: f.dados.receitas.filter((r) => r.situacao !== 'cancelada').flatMap((r) => r.itens.map((i) => i.nome)) };
    rota.vai('/receita');
  }
  function abreParte(q: ParteId | null, ficha: string, de: Origem): void {
    if (q && partesDela.some((x) => x.id === q)) return vaiParte(q);
    pop = { q: 'medidas', ficha, de };
  }
  function guardou(q: ParteId | null): void {
    if (q) vivo.le(q);
    mediu++;
  }
  async function resolveFicha(x: Falta, de: Origem): Promise<void> {
    const p = soltas.find((q) => q.id === x.id);
    if (!p) return;
    if (p.falta) return abreParte(p.parte, p.id, de);
    try {
      await p.guarda();
      avisos.mostra(`${p.nome}: guardado`);
      guardou(p.parte);
    } catch (e) {
      avisos.ruim(recado(e));
      abreParte(p.parte, p.id, de);
    }
  }
  function resolve(x: Falta, de: Origem): void {
    if (x.tipo === 'ficha') void resolveFicha(x, de);
    else if (x.tipo === 'lacuna') noTextoFaz(() => escrita?.lacuna());
    else if (x.tipo === 'receita') void vaiReceita();
    else if (x.tipo === 'texto') noTextoFaz(() => escrita?.noFim());
    else if (x.tipo === 'ia') f.contaDaIa(true).then(() => avisos.mostra('Anotado: o paciente soube da ajuda da IA', () => void f.contaDaIa(false).catch((e: unknown) => avisos.ruim(recado(e)))), (e: unknown) => avisos.ruim(recado(e)));
    else {
      const q = naMargem.find((n) => !n.feito && n.tipo !== 'corpo');
      if (q) age(q, de);
    }
  }
  function puxaMarcas(de: Atendimento): void {
    const novas = de.marcas.filter((m) => !f.marcas.some((x) => mesmoLugar(x, m))).map((m) => ({ ...m, id: uuid7() }));
    if (novas.length) f.marca([...f.marcas, ...novas]);
    avisos.mostra(novas.length ? 'As marcas da outra vez estão no corpo' : 'Essas marcas já estão no corpo');
  }
  const proximo = $derived(proximoDe(agenda.doDia(sessao.hoje), f.dados.profissional.id, new Date(sessao.agora).toISOString(), a.compromisso_id ?? null));
  let adendo = $state('');

  function sai(e: BeforeUnloadEvent): void {
    if (f.pendente || soltas.length || videoAqui.aberto) e.preventDefault();
  }
</script>

<svelte:window
  onbeforeunload={sai}
  onpagehide={() => f.despede()}
  ononline={() => { f.acorda(); for (const l of leituras) l.acorda(); }}
  onkeydown={(e) => {
    if (e.key === 'F2' && f.minha && !document.querySelector('dialog[open]')) {
      e.preventDefault();
      const volta = e.shiftKey;
      noTextoFaz(() => escrita?.lacuna(volta));
    }
  }}
/>

<div class={['pagina', { com: f.minha }]}>
  <header class="linha larga quebra">
    <div class="linha titulo">
      {#if !aberta}<span class="ok sobe"><Icone nome="certo" /></span>{/if}
      <div><h1><Pessoa id={p.id} {nome} /></h1><p class="sub">{sub}</p></div>
    </div>
    <div class="linha quebra">
    {#if comVideo && f.minha && !temVideo && !parte.largo}<button class="bt solto" onclick={() => (querVideo = true)}>Vídeo</button>{/if}
    {#if f.minha || (!aberta && !f.dados.enganado_em && sessao.pode('EditarProntuario') && f.dados.profissional.id === sessao.eu?.usuario.profissional_id)}<button class="bt solto" onclick={(e) => (pop = { q: 'engano', de: origemDe(e) })}>{pal.Um} errado</button>{/if}
    {#if aberta && doDia(f.dados.comecou_em) === sessao.hoje}<p class="tempo" aria-label="{duracao(minutos)} de {pal.ato}"><i></i>{duracao(minutos)}</p>
    {:else if !aberta && sessao.pode('EditarProntuario') && sessao.eu?.usuario.profissional_id}<button class="bt" onclick={(e) => (pop = { q: 'adendo', de: origemDe(e) })}>Escrever complemento</button>{/if}
    </div>
  </header>
  {#if f.dados.enganado_em}<p class="antigo sobe"><span class="cresce"><b>Este registro não é de {nome}.</b> Marcado como engano em {diaCheio(doDia(f.dados.enganado_em))}: {f.dados.enganado_motivo}</span></p>{/if}

  {#if aberta && doDia(f.dados.comecou_em) !== sessao.hoje}
    <p class="antigo sobe"><span class="cresce"><b>Este atendimento é de {diaLongo(doDia(f.dados.comecou_em))}.</b> Ficou aberto desde aquele dia. Se já acabou, encerre antes de abrir outro.</span></p>
  {/if}
  <section class="agora" aria-label="O que importa agora">
    <button class={['cel', { alergia: f.dados.alergias.length || contada || naoRegistrada || antiga }]} onclick={(e) => (pop = { q: 'alergia', ...((naoRegistrada || contada) && { sub: naoRegistrada || contada }), de: origemDe(e) })}>
      <Icone nome={f.dados.alergias.length || contada || naoRegistrada || antiga ? 'alerta' : f.dados.alergia_perguntada ? 'certo' : 'duvida'} /><span class="cresce"><b class="inteiro">{f.dados.alergias[0] ? `Alergia a ${f.dados.alergias.map((x) => x.substancia.toLowerCase()).join(', ')}` : semAlergia(f.dados.alergia_perguntada, Boolean(contada || naoRegistrada || antiga), f.dados.alergia_negada_no_texto)}</b><small>{naoRegistrada ? `Você escreveu alergia a ${naoRegistrada.toLowerCase()}. Registre` : antiga ? `${estaEscrita(antiga)}. Confira` : contada ? `Contou alergia a ${contada}. Confira` : (pal.receita && naoConheco(f.dados.alergias)) || (f.dados.alergias[0]?.reacao ?? (f.dados.alergias.length ? 'Toque para ver' : f.dados.alergia_perguntada ? naoTem(f.dados.alergia_perguntada) : registraAlergia() ? 'Pergunte, e toque para guardar' : 'Toque para ver'))}</small></span>
    </button>
    {#if sessao.tem('modelos_especialidade')}{#await import('./Sinais.svelte') then { default: Sinais }}<Sinais paciente={p.id} onabre={(de) => (pop = { q: 'medidas', ficha: 'sinais', de })} />{/await}{/if}
    {#if passos[0]}
      <button class="cel" onclick={(e) => (pop = { q: 'ultima', de: origemDe(e) })}>
        <span class="cresce"><b class="corta">{alta(diaLongo(doDia(passos[0].quando)).split(', ')[1]!)}</b><small class="corta">{ultima?.marcas[0] ? `${nomeDaMarca(ultima.marcas[0])}, ${dizMarca(ultima.marcas[0])}` : (passos[0].resumo ?? `Com ${passos[0].profissional ?? ''}`)}</small></span>
      </button>
    {:else if historia.estado === 'lendo'}<div class="cel" role="status"><span><b>Lendo a história</b><small>As consultas de antes aparecem aqui</small></span></div>
    {:else if historia.estado === 'falhou'}<button class="cel" onclick={() => void historia.le()}><span class="cresce"><b>Não deu para ler a história</b><small>Toque para tentar de novo</small></span></button>
    {:else}<div class="cel"><span><b>Primeira vez aqui</b><small>Sem {pal.ato} anterior</small></span></div>{/if}
    {#if historia.estado === 'pronto' && passos[0]?.tipo !== 'atendimento'}{#await import('../pacientes/Trouxe.svelte') then { default: Trouxe }}<Trouxe id={p.id} alergias={f.dados.alergias} onalergia={(de) => (pop = { q: 'alergia', de })} />{/await}{/if}
    {#if contou}<button class={['cel', { contou: contou.situacao === 'enviada' }]} onclick={(e) => (pop = { q: 'contou', de: origemDe(e) })}><span class="cresce"><b class="corta">Contou antes de chegar</b><small class="corta">{contou.respostas?.conta || contou.respostas?.motivo || contou.perguntas?.[0]?.resposta || 'Toque para ler'}</small></span></button>
    {:else if respostas.estado === 'falhou'}<button class="cel" onclick={() => void respostas.le()}><span class="cresce"><b>Não deu para ler o que contou</b><small>Toque para tentar de novo</small></span></button>{/if}
    {#each remedios as r (r.nome)}
      <button class="cel" disabled={!f.minha || !sis.receita || !sessao.pode('Prescrever')} onclick={() => vaiReceita()}><span class="cresce"><b class="corta">{r.nome}</b><small class="corta">{como?.(r) || (r.continuo ? 'uso contínuo' : '')}</small></span></button>
    {/each}
    <div class="cel"><span class="cresce"><b class="corta">{p.convenio ?? 'Particular'}</b><small>{!sis.receita ? 'Quem paga' : f.dados.receitas.length ? `${f.dados.receitas.length} receita${f.dados.receitas.length > 1 ? 's' : ''} nesta ${pal.ato}` : 'Sem receita ainda'}</small></span></div>
  </section>
  {#if sis.receita && minhaFolha && prescreve && f.dados.alergias.length && assinadas.length}{#await import('./BateuDepois.svelte') then { default: BateuDepois }}<BateuDepois paciente={p.id} alergias={f.dados.alergias} {assinadas} onabre={(id) => receitaAqui ? vaiParte(receitaAqui) : rota.vai(`/receita/${id}`)} />{/await}{/if}
  {#if partesDela.length > 1}{#await import('../areas/atendimento/Partes.svelte') then { default: Partes }}<Partes partes={partesDela} parte={parte.id} {vivo} texto={f.texto.trim() ? (f.minha ? salvo : 'Escrita') : aberta ? 'Em branco' : ''} onmuda={vaiParte} />{/await}{/if}

  <div class={['meio', { largo: parte.largo || (noTexto && !temLado && !temVideo), lado: !noTexto, vendo: videoAqui.grande && temVideo && !parte.largo }]}>
    {#each partesDela as x (x.id)}{#if abertas.includes(x.id)}
      <section class="cartao aberta" hidden={x.id !== parte.id} aria-label={x.nome}>{#await import('../areas/atendimento/ParteAberta.svelte') then { default: ParteAberta }}<ParteAberta p={x} paciente={p.id} {nome} atendimento={a.id} leitura={!f.minha} {vivo} ontexto={poeNoTexto} onmediu={() => mediu++} onvai={vaiParte} onreceita={() => void f.recarrega().catch(() => {})} texto={async () => { await f.guardaTudo(); return f.texto; }} />{/await}</section>
    {/if}{/each}
    <div class="esq" hidden={parte.largo}>
      {#if f.minha}
        <section class="cartao folha" aria-label="Evolução de hoje">
          <div class="ajuda" role="toolbar" aria-label="Ajuda para escrever">
            {#if dita}{#await import('./Ditar.svelte') then { default: Ditar }}<Ditar solto parado={Boolean(pop) || Boolean(escuta && escuta.id)} ondito={(t) => escrita?.dita(t)} />{/await}{/if}
            {#if livre}
            {#if passos.length}<button class="bt solto" onclick={(e) => (pop = { q: 'ultima', de: origemDe(e) })}>Copiar a última</button>{/if}
            <button class="bt solto" onclick={(e) => (pop = { q: 'modelos', de: origemDe(e) })}>Modelos</button>
            <button class="bt solto" title="Ou digite / no texto" onclick={(e) => (pop = { q: 'frases', de: origemDe(e) })}><b>/</b>Frases</button>
            {#if escuta && !escuta.id && !videoAqui.aberto}<button class="bt solto" onclick={(e) => (pop = { q: 'ouvir', de: origemDe(e) })}><Gota t={18} />Ouvir a {pal.ato}</button>{/if}
            {#if escuta && conversa && !escuta.id}<button class="bt solto sobe" onclick={(e) => (pop = { q: 'organiza', gravacao: conversa, de: origemDe(e) })}>Do que foi dito</button>{/if}
            {#if organiza && semTitulos(f.texto).length > 20}<button class="bt solto sobe" onclick={(e) => (pop = { q: 'organiza', de: origemDe(e) })}><Gota t={18} />Organizar</button>{/if}
            {/if}
            <span class={['salvo', f.estado]} role="status">{#if f.estado === 'sem_conexao'}<Icone nome="semrede" />{/if}{salvo}{#if f.outro && !pop}<button class="bt link" onclick={() => (pop = { q: 'conflito' })}>Resolver</button>{/if}</span>
            {#if nLacunas}<button class="bt lac sobe" title="F2 leva para a próxima" onclick={() => escrita?.lacuna()}>{nLacunas === 1 ? '1 lacuna' : `${nLacunas} lacunas`}<kbd>F2</kbd></button>{/if}
          </div>
          {#if f.marcas.length || Object.keys(f.exame).length || f.dados.ajuda_ia.length}<div class="fichas" role="group" aria-label="Vai junto do texto">
            {#each f.marcas as m (m.id)}
              <button class="ficha sobe" onclick={() => corpo?.abreMarca(m.id)}>{#if m.forca !== null}<b class="n" style:color={textoDaForca(m.forca)}>{m.forca}</b>{/if}<span><b>{nomeDaMarca(m)}</b>{m.tipo ? `, ${m.tipo.toLowerCase()}` : ''}</span></button>
            {/each}
            {#each Object.entries(f.exame) as [k, x] (k)}
              <button class="ficha sobe" onclick={() => corpo?.abreOrgao(k)}><i class="ponto" style:background="var(--{ESTADOS[x.e].tom})"></i><span><b>{orgaoDe(k)?.nome ?? k}</b>{x.t[0] ? `: ${x.t[0].toLowerCase()}` : ''}</span></button>
            {/each}
            {#if f.dados.ajuda_ia.length}<button class="ficha ajudou sobe" onclick={(e) => (pop = { q: 'ajuda', de: origemDe(e) })}>{dizCurto(f.dados.ajuda_ia)}{f.dados.ajuda_ia_contada_em ? `, e o ${pal.dono} soube` : ''}</button>{/if}
          </div>{/if}
          <Escrita bind:this={escrita} texto={f.texto} parcial={voz.parcial} convite={`Escreva ${dita ? 'ou dite ' : ''}a ${sis.partes[0]!.nome.toLowerCase()}`} achados={notas} frases={[...frases, ...frasesDe(sis.id).filter((x) => !frases.some((y) => y.atalho === x.atalho))]} onescreve={(t) => f.escreve(t)} onachado={age} onignora={(x) => { ignorados.push(x.chave); avisos.mostra('Deixado de lado. O texto fica como está', () => (ignorados = ignorados.filter((k) => k !== x.chave))); }} />
        </section>
      {:else}
        <section class="cartao folha lida" aria-label="Evolução">
          <div class="linha larga quebra"><h2>Evolução de {diaCheio(doDia(f.dados.comecou_em))}</h2>{#if f.dados.encerrado_em}<span class="etiqueta feito">Encerrada às {horaDe(f.dados.encerrado_em, sessao.fuso)}</span>{:else}<span class="etiqueta atencao">Em andamento</span>{/if}<button class="bt solto" onclick={(e) => (pop = { q: 'papel', de: origemDe(e) })}>Ver o papel</button>{#if !aberta && prescreve}<button class="bt solto" onclick={(e) => void verPapeis(origemDe(e))}>Receita e outros papéis</button>{/if}</div>
          <dl>
            {#each lido as x (x.k)}<div class={['parte', { inteira: !x.nome }]}><dt class={{ 'so-leitor': !x.nome }}>{x.nome || 'Evolução'}</dt><dd>{x.t}</dd></div>{:else}<p class="apoio">Nada escrito{aberta ? ' ainda' : ''}.</p>{/each}
            {#if f.marcas.length || Object.keys(f.exame).length}<div class="parte"><dt>No corpo</dt><dd>{[...f.marcas.map((m) => `${nomeDaMarca(m)}, ${dizMarca(m)}`), ...Object.entries(f.exame).map(([k, x]) => `${orgaoDe(k)?.nome ?? k}: ${x.t.join(', ').toLowerCase() || ESTADOS[x.e].nome.toLowerCase()}`)].join('\n')}</dd></div>{/if}
            {#if f.dados.ajuda_ia.length}<div class="parte"><dt>Ajuda da IA</dt><dd>{dizAjuda(f.dados, f.dados.profissional.nome, pal.dono)}</dd></div>{/if}
          </dl>
          {#each f.dados.adendos as d (d.id)}
            <div class="parte sobe"><div><b>Complemento</b><p class="miudo">{diaCheio(doDia(d.criado_em))}, {horaDe(d.criado_em, sessao.fuso)}</p></div><div><p class="lido">{d.texto}</p><p class="miudo">{typeof d.autor === 'string' ? d.autor : (d.autor?.nome ?? '')}</p></div></div>
          {/each}
          {#if !aberta && f.caneta}{#if f.caneta.digital}<p class="miudo">A evolução foi assinada com o seu certificado digital.</p>{:else if f.caneta.aviso}<p class="antigo sobe" role="status"><span class="cresce"><b>A evolução ficou para assinar à mão.</b> {porQueNaoAssinou(f.caneta.aviso)}</span></p>{/if}{/if}
          {#if !aberta}<p class="miudo fim">Atendimento encerrado não se edita. O que faltou entra como complemento.</p>{/if}
        </section>
      {/if}
      {#if porFazer.length}{#await import('./PorFazer.svelte') then { default: PorFazer }}<PorFazer l={porFazer} onfaz={age} onresolvi={(x) => { ignorados.push(x.chave); avisos.mostra('Saiu da lista', () => (ignorados = ignorados.filter((k) => k !== x.chave))); }} />{/await}{/if}
      {#if !aberta && minhaFolha && f.dados.compromisso_id && f.dados.encerrado_em && doDia(f.dados.encerrado_em) === sessao.hoje && sessao.pode('ReceberNoBalcao')}
        <div class="sem-papel recebe-aqui">{#await import('../pix/Falta.svelte') then { default: Recebe }}<Recebe compromisso={f.dados.compromisso_id} />{/await}</div>
      {/if}
      {#if !aberta && proximo && minhaFolha && sessao.pode('EditarProntuario')}
        <button class="cartao carta seguir sobe" disabled={indo} onclick={() => atende(proximo)}><Gota t={30} /><span class="cresce"><small>{proximo.situacao === 'chegou' ? 'Atender a seguir' : 'A seguir na agenda'}</small><b>{proximo.paciente.nome}, às {horaDe(proximo.inicio, sessao.fuso)}</b></span></button>
      {/if}
    </div>
    <aside hidden={parte.largo || !((noTexto && temLado) || temVideo)}>
      {#if comVideo && !parte.largo}<div class="video" hidden={!temVideo}>{#await import('../video/NaConsulta.svelte') then { default: NaConsulta }}<NaConsulta atendimento={a.id} compromisso={a.compromisso_id} paciente={p.id} {nome} {aberta} quer={querVideo} onmarca={(m) => f.minha && f.marca([...f.marcas, ...m])} ontem={(q) => (temVideo = q)} />{/await}</div>{/if}
      <div class="corpo-ao-lado" hidden={!noTexto || !temLado}>
      {#if !sis.corpo}{#await import('../areas/atendimento/AoLado.svelte') then { default: AoLado }}<AoLado {f} {vivo} onboca={() => vaiParte('boca')} bind:corpo {nome} vez={mediu} />{/await}
      {:else if Corpo3d}<Corpo3d bind:this={corpo} marcas={f.marcas} exame={f.exame} leitura={!f.minha} onmarcas={(m) => f.marca(m)} onexame={(x) => f.examina(x)} />
      {:else if corpoFalhou}<div class="pilha"><h2>Onde dói</h2><p class="apoio">O corpo não carregou. Pode ser a internet.</p><button class="bt" onclick={buscaCorpo}>Tentar de novo</button></div>
      {:else}<div class="espera"><h2>Onde dói</h2></div>{/if}
      </div>
    </aside>
  </div>
</div>

{#if f.minha}
  <footer class="pe">
    <div class="linha" role="group" aria-label="Preparar para a saída">
      {#if (sis.receita || sis.cuidado) && sessao.pode('Prescrever')}<button class="bt solto" onclick={() => vaiReceita()}>{sis.cuidado ? 'Prescrição' : 'Receita'}{#if f.dados.receitas.some((r) => r.situacao === 'assinada')}<span class="certo"><Icone nome="certo" /></span>{/if}</button>{/if}
      <button class="bt solto" onclick={(e) => { const x = naMargem.find((q) => q.tipo === 'retorno') ?? null; pop = { q: 'retorno', a: x, dias: x?.dias ?? null, de: origemDe(e) }; }}>{daVolta(sessao.sistema.id).nome}{#if feitos.some((x) => x.startsWith('retorno'))}<span class="certo"><Icone nome="certo" /></span>{/if}</button>
      <button class="bt solto" onclick={(e) => (pop = { q: 'alergia', ...(naoRegistrada && { sub: naoRegistrada }), de: origemDe(e) })}>Alergia</button>
      {#if sessao.tem('esterilizacao')}<button class="bt solto" onclick={(e) => (pop = { q: 'material', de: origemDe(e) })}>Material</button>{/if}
      {#if prescreve}<button class="bt solto" onclick={(e) => (pop = { q: 'documento', de: origemDe(e) })}>Documento{#if papeis.length}<span class="certo"><Icone nome="certo" /></span>{/if}</button>{/if}
    </div>
    <div class="linha fecho">
      {#if a.compromisso_id && sessao.eu?.convenios}{#await import('../convenios/Aviso.svelte') then { default: AvisoConvenio }}<AvisoConvenio compromisso={a.compromisso_id} linha />{/await}{/if}
      {#if falta[0]}<button class="bt solto falta" onclick={(e) => (falta.length > 1 ? (pop = { q: 'falta', de: origemDe(e) }) : resolve(falta[0]!, origemDe(e)))}><i></i>Falta: {falta[0].texto[0]!.toLowerCase()}{falta[0].texto.slice(1)}{falta.length > 1 ? ` e mais ${falta.length - 1}` : ''}</button>
      {:else}<span class="linha certo tudo">Tudo no lugar</span>{/if}
      <button class="bt tinta" onclick={(e) => (pop = { q: 'encerrar', de: origemDe(e) })}><span>Encerrar<span class="resto">&nbsp;atendimento</span></span></button>
    </div>
  </footer>
{/if}

{#if pop?.q === 'papel'}
  {#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Atendimento de {p.nome}" folhas={[{ nome: 'Atendimento', caminho: `/atendimentos/${a.id}/papel` }]} de={pop.de} onfecha={fecha} />{/await}
{:else if pop?.q === 'papeis'}
  {const x = $derived(pop)}
  {#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Papéis de {nome}" folhas={x.folhas} de={x.de} onfecha={fecha} />{/await}
{:else if pop?.q === 'alergia'}
  {const x = $derived(pop)}
  {#await import('./PopAlergia.svelte') then { default: PopAlergia }}<PopAlergia paciente={p.id} nome={p.nome_social ?? p.nome} escritas={semRepetir(f.dados.alergias_escritas, [naoRegistrada ?? ''])} negada={f.dados.alergia_negada_no_texto} alergias={f.dados.alergias} perguntada={f.dados.alergia_perguntada} substancia={x.sub ?? ''} de={x.de} leitura={!registraAlergia()} onfecha={fecha} onmuda={() => f.recarrega()} />{/await}
{:else if pop?.q === 'material'}
  {#await import('../vigilancia/PopMaterial.svelte') then { default: PopMaterial }}<PopMaterial atendimento={{ id: a.id, nome }} paciente={p.id} escreve={f.minha} de={pop.de} onfecha={fecha} />{/await}
{:else if pop?.q === 'retorno'}
  {const x = $derived(pop.a)}
  {const dias = $derived(pop.dias)}{const de = $derived(pop.de)}
  {#await import('./PopRetorno.svelte') then { default: PopRetorno }}<PopRetorno a={f.dados} {dias} {de} onfecha={fecha} onescreve={(t, dia) => { feitos.push(x?.chave ?? 'retorno'); volta = dia; if (f.minha) f.escreve(juntaParte(f.texto, 'orienta', t)); }} />{/await}
{:else if pop?.q === 'documento'}
  {const de = $derived(pop.de)}
  {#await import('./PopDocumento.svelte') then { default: PopDocumento }}<PopDocumento nome={primeiro(nome)} feitos={papeis} {de} onfecha={fecha} oncria={(m) => fazPapel(m, null)} onabre={(d) => rota.vai(`/documentos/${d.id}`)} />{/await}
{:else if pop?.q === 'engano'}
  {const de = $derived(pop.de)}
  {#await import('./PopEngano.svelte') then { default: PopEngano }}<PopEngano a={f.dados} {de} guarda={() => f.guardaTudo()} onfecha={fecha} onmudou={() => (f.dados.situacao === 'aberto' ? onoutra() : f.recarrega())} />{/await}
{:else if pop?.q === 'ultima'}
  {const de = $derived(pop.de)}
  {#await import('./PopUltima.svelte') then { default: PopUltima }}<PopUltima {nome} {passos} {de} leitura={!f.minha} onfecha={fecha} onpuxa={(k, t) => f.escreve(juntaParte(f.texto, k, t))} onmarcas={puxaMarcas} />{/await}
{:else if pop?.q === 'contou' && contou}
  {const de = $derived(pop.de)}{const x = $derived(contou)}
  {#await import('./PopRespostas.svelte') then { default: PopRespostas }}<PopRespostas {x} {de} leitura={!f.minha} onfecha={fecha} onpuxa={(t) => f.escreve(juntaParte(f.texto, 'queixa', t))} onconfere={() => void respostas.le()} />{/await}
{:else if pop?.q === 'modelos' || pop?.q === 'frases'}
  {const q = $derived(pop.q)}{const de = $derived(pop.de)}
  {#await import('./PopTexto.svelte') then { default: PopTexto }}<PopTexto {q} {de} {frases} area={sis.id} prontas={frasesDe(sis.id)} selecao={escrita?.selecao() ?? ''} temTexto={lido.length > 0} onfecha={fecha} extras={partesDela.filter((x) => x.id !== 'imagens' && x.id !== 'calculos').length > 1 ? [] : ([['modelos_especialidade', 'medidas', 'Medidas e escalas'], ['vacinas', 'vacinas', 'Carteira de vacinas']] as const).filter(([m]) => sessao.tem(m)).map(([, q, nome]) => ({ nome, faz: () => (pop = { q, de }) }))} onmudou={lerFrases} onfrase={(t) => escrita?.insere(t)}
    onmodelo={(t) => { const antes = lido.length ? `${f.texto.trimEnd()}\n\n` : ''; escrita?.tudo(antes + t); setTimeout(() => escrita?.lacuna(false, antes.length), 50); }} />{/await}
{:else if pop?.q === 'medidas'}
  {const de = $derived(pop.de)}{const qual = $derived(pop.ficha)}
  {#await import('../areas/ficha/PopFicha.svelte') then { default: PopFicha }}<PopFicha paciente={p.id} {nome} atendimento={a.id} ficha={qual} leitura={!f.minha} {de} onfecha={fecha} ontexto={poeNoTexto} onmudou={() => { mediu++; vivo.tudo(); }} />{/await}
{:else if pop?.q === 'vacinas'}
  {const de = $derived(pop.de)}
  {#await import('../areas/vacinas/PopVacinas.svelte') then { default: PopVacinas }}<PopVacinas paciente={p.id} {nome} {de} onfecha={fecha} />{/await}
{:else if pop?.q === 'conta' && vivo.contas}
  {const x = $derived(pop)}
  {#await import('../areas/calculos/PopConta.svelte') then { default: PopConta }}<PopConta id={x.id} de={x.de} contas={vivo.contas} atendimento={a.id} leitura={!f.minha} ontexto={poeNoTexto} onfecha={fecha} onguardou={() => mediu++} />{/await}
{:else if pop?.q === 'ouvir'}
  {#await import('../ia/PopOuvir.svelte') then { default: PopOuvir }}<PopOuvir atendimento={a.id} nome={primeiro(nome)} de={(pop as { de: Origem }).de} onfecha={fecha} />{/await}
{:else if pop?.q === 'organiza'}
  {const g = $derived(pop.gravacao)}{const de = $derived(pop.de)}
  {#await import('../ia/PopRascunho.svelte') then { default: PopRascunho }}<PopRascunho atendimento={a.id} texto={f.texto} gravacao={g} {de} onfecha={fecha} onaplica={(t) => escrita?.tudo(t)} onajuda={(x) => f.ajudou(x)} onapaga={() => (conversa = '')} />{/await}
{:else if pop?.q === 'ajuda'}
  {const de = $derived(pop.de)}
  {#await import('../ia/PopAjuda.svelte') then { default: PopAjuda }}<PopAjuda {f} {de} onfecha={fecha} />{/await}
{:else if pop?.q === 'conflito' && f.outro}
  {#await import('./PopConflito.svelte') then { default: PopConflito }}<PopConflito {f} onfecha={fecha} />{/await}
{:else if pop?.q === 'falta'}
  <Pop titulo="O que falta" sub={falta.some((x) => x.impede) ? 'O que tem a marca cheia segura o encerramento.' : 'Nada disto impede de encerrar.'} de={pop.de} onfecha={fecha}>
    {#snippet children(fechaPop)}
      <div class="lista">{#each falta as x, i (x.texto)}<button class="item linha sobe" style:--i={i} data-foco={i === 0 || undefined} onclick={(e) => { const de = origemDe(e); fechaPop(); setTimeout(() => resolve(x, de), 150); }}><i class={{ forte: x.impede }}></i><span class="cresce"><b>{x.texto}</b>{#if x.porque}<small>{x.porque}</small>{/if}</span><span class="acao">{x.acao}</span></button>{/each}</div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'encerrar'}
  {const de = $derived(pop.de)}
  {#await import('./Encerra.svelte') then { default: Encerra }}<Pop capa="assina" titulo="Encerrar o atendimento" sub="Depois disso o texto não muda. O que faltar entra como complemento." {de} largura={420} onfecha={fecha}>
    {#snippet children(fechaPop)}
      <Encerra {f} {nome} {falta} {nLacunas} tratamentos={porContar} fecha={fechaPop} onresolve={resolve} onparte={abreParte} onguardou={guardou} onassinou={() => void verPapeis(undefined)} onreceita={() => void vaiReceita()}
        onpapel={(x) => (x.tipo === 'documento' ? rota.vai(`/documentos/${x.id}`) : receitaAqui ? vaiParte(receitaAqui) : rota.vai(`/receita/${x.id}`))} />
    {/snippet}
  </Pop>{/await}
{:else if pop?.q === 'adendo'}
  {const de = $derived(pop.de)}
  {#await import('./PopAdendo.svelte') then { default: PopAdendo }}<PopAdendo atendimento={a.id} bind:texto={adendo} dita={Boolean(dita)} {de} onfecha={fecha} onassinado={() => f.recarrega()} />{/await}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 16px;
    align-content: start;
    min-height: calc(100dvh - 121px);
  }
  .antigo {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .titulo {
    gap: 16px;
  }
  .sub {
    margin-top: 4px;
    color: var(--tinta-2);
  }
  .ok {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 50%;
    background: var(--feito-suave);
    color: var(--feito);
  }
  .tempo {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 11px;
    border-radius: 7px;
    background: var(--ambar-suave);
    color: var(--atencao);
    font-size: 13px;
    font-weight: 600;
  }
  .tempo i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ambar);
    animation: pulsa 1.8s ease-in-out infinite alternate;
  }
  @keyframes pulsa {
    to {
      box-shadow: 0 0 0 4px rgb(249 181 43 / 0.28);
    }
  }
  /* Uma faixa só, lida da esquerda para a direita: o risco vem primeiro. */
  .agora {
    display: flex;
    overflow-x: auto;
    scrollbar-width: none;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .cel {
    display: flex;
    flex: 1 1 172px;
    align-items: center;
    gap: 10px;
    min-width: 172px;
    min-height: 52px;
    padding: 7px 16px;
    line-height: 1.35;
    text-align: left;
    transition: background-color 140ms;
  }
  .cel + .cel {
    border-left: 1px solid var(--linha);
  }
  button.cel:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .cel span {
    min-width: 0;
  }
  .cel b,
  .cel small {
    display: block;
  }
  /* Alergia nunca aparece cortada: a segunda substância pode ser a que importa. */
  .inteiro {
    overflow-wrap: anywhere;
  }
  .cel b {
    font-weight: 600;
  }
  .cel small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .cel.contou {
    background: var(--suave);
  }
  .cel.alergia,
  .cel.alergia:hover:not(:disabled) {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .cel.alergia small {
    color: inherit;
  }
  .meio {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 392px;
    gap: 16px;
  }
  .meio.lado {
    grid-template-columns: minmax(0, 1fr) minmax(340px, 420px);
  }
  .meio.largo {
    grid-template-columns: minmax(0, 1fr);
  }
  .aberta {
    align-self: start;
    min-width: 0;
    padding: 18px 24px 24px;
    border-radius: var(--r-g);
  }
  .aberta[hidden],
  .esq[hidden],
  aside[hidden] {
    display: none;
  }
  .esq {
    display: grid;
    grid-template-rows: 1fr;
    grid-auto-rows: auto;
    gap: 14px;
    min-width: 0;
  }
  aside {
    position: sticky;
    top: 76px;
    align-self: start;
    padding: 14px 16px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: linear-gradient(var(--nevoa), var(--papel) 40%);
  }
  .video:not([hidden]) + .corpo-ao-lado:not([hidden]) {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--linha);
  }
  /* O vídeo grande troca de lugar com o texto: ele fica no meio, e a escrita continua do lado. */
  .meio.vendo {
    grid-template-columns: minmax(360px, 1fr) minmax(0, 1.5fr);
  }
  .vendo .corpo-ao-lado {
    display: none;
  }
  .espera {
    min-height: 620px;
  }
  .folha {
    display: flex;
    flex-direction: column;
    border-radius: var(--r-g);
    padding: 0 24px 22px 28px;
  }
  .ajuda {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 2px;
    margin: 0 -24px 14px -28px;
    padding: 6px 12px 6px 16px;
    border-bottom: 1px solid var(--linha);
  }
  .ajuda .bt {
    padding: 0 12px;
    font-size: 13px;
  }
  .salvo {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: var(--alvo);
    margin-left: auto;
    padding: 0 12px;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .salvo.sem_conexao,
  .salvo.conflito,
  .salvo.recusado {
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-weight: 600;
  }
  .ajuda .lac {
    border-color: transparent;
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  kbd {
    padding: 1px 7px;
    border-radius: 6px;
    background: var(--papel);
    font: inherit;
    font-size: 12.5px;
  }
  .fichas {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-height: var(--alvo);
    margin-bottom: 14px;
  }
  .ficha {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    min-height: 30px;
    padding: 0 11px 0 9px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    background: var(--papel);
    font-size: 13px;
  }
  @media (pointer: coarse) {
    .ficha {
      min-height: var(--alvo);
    }
  }
  .fichas b {
    font-weight: 600;
  }
  .fichas .n {
    font-size: 14px;
    letter-spacing: -0.03em;
  }
  .lida {
    padding: 22px 32px 20px;
  }
  .lida dl {
    margin-top: 16px;
  }
  .parte {
    display: grid;
    grid-template-columns: 110px minmax(0, 1fr);
    gap: 20px;
    padding: 13px 0;
    border-top: 1px solid var(--linha);
  }
  dt,
  .parte b {
    font-weight: 600;
  }
  .parte dd,
  .lido {
    font-size: 14px;
    line-height: 1.55;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .inteira {
    display: block;
  }
  .inteira dd {
    max-width: 72ch;
    font-size: 15px;
    line-height: 1.65;
  }
  .fim {
    padding-top: 14px;
    border-top: 1px solid var(--linha);
  }
  .seguir {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 76px;
    padding: 12px 22px;
  }
  .seguir small {
    display: block;
    color: var(--tinta-2);
  }
  .seguir b {
    font-size: 15px;
    font-weight: 600;
  }
  .pe {
    position: sticky;
    bottom: var(--menu);
    z-index: 4;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
    padding: 10px 24px;
    border-top: 1px solid var(--linha);
    background: var(--papel);
  }
  .pe .linha {
    gap: 4px;
  }
  .pe .solto {
    min-height: var(--alvo-g);
    padding: 0 10px;
  }
  .pe .tinta {
    min-height: var(--alvo-g);
    padding: 0 22px;
    font-size: 14px;
  }
  .pe > :first-child {
    margin-left: -10px;
  }
  .pe .fecho {
    gap: 8px 14px;
    margin-left: auto;
  }
  .certo {
    color: var(--feito);
  }
  .tudo {
    font-size: 13px;
    font-weight: 600;
  }
  /* Com pendência do convênio ao lado, "Tudo no lugar" seria mentira. */
  .fecho:has(:global(.frase)) .tudo {
    display: none;
  }
  .falta {
    color: var(--atencao);
    font-size: 13px;
  }
  .falta i,
  .item i {
    flex: none;
    width: 12px;
    height: 12px;
    border-radius: 50% 50% 50% 8%;
    background: var(--ambar);
    transform: rotate(135deg);
  }
  .item {
    width: 100%;
    min-height: 46px;
    padding: 6px 12px;
    border-radius: var(--r);
    gap: 14px;
  }
  .item:hover {
    background: var(--nevoa);
  }
  .item b {
    font-weight: 600;
  }
  .item small {
    display: block;
    color: var(--tinta-2);
  }
  .item .forte {
    background: var(--critico);
  }
  .acao {
    color: var(--link);
    font-weight: 600;
    font-size: 13px;
  }
  .lista {
    margin: 0 -8px;
  }
  @media (max-width: 1180px) {
    .meio,
    .meio.lado,
    .meio.vendo {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
    }
  }
  @media (max-width: 760px) {
    .cel:first-child {
      min-width: 216px;
    }
    .aberta {
      padding: 14px 16px 18px;
    }
    .folha {
      padding: 6px 16px 18px;
    }
    .ajuda {
      margin-inline: -16px;
      padding-inline: 8px;
    }
    .agora {
      grid-template-columns: 1fr 1fr;
    }
    .parte {
      grid-template-columns: 1fr;
      gap: 2px;
    }
    /* No dedo a folha é comprida: encerrar e o que se prepara para a saída ficam à mão, numa linha que corre de lado. */
    .pe {
      gap: 0 8px;
      padding: 8px 16px;
    }
    .pe > :first-child {
      flex: 1 1 160px;
      min-width: 0;
      margin-left: -8px;
      overflow-x: auto;
      flex-wrap: nowrap;
      scrollbar-width: none;
      mask-image: linear-gradient(to right, var(--tinta) calc(100% - 22px), transparent);
    }
    .pe .solto {
      flex: none;
      padding: 0 8px;
    }
    .pe .fecho {
      display: contents;
    }
    .pe .falta {
      order: -1;
      width: 100%;
      min-height: 44px;
      padding: 0;
      justify-content: flex-start;
    }
    .pe .fecho :global(.frase) {
      order: -1;
      width: 100%;
    }
    .pe .tinta {
      flex: none;
    }
    .tudo,
    .resto {
      display: none;
    }
    /* Com o teclado aberto, a tela é de quem escreve. Na tela baixa também: preso, o rodapé taparia a caixa do texto. */
    @media (max-height: 640px) {
      .pe {
        position: static;
      }
    }
    :global(body:has(textarea:focus)) .pe {
      position: static;
    }
    .salvo {
      margin-left: 0;
    }
  }
</style>
