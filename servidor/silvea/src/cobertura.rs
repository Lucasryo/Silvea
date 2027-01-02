//! Nenhuma escrita nasce sem dizer como volta. Este teste lê as rotas do código e as tabelas do banco, e cobra
//! uma resposta para cada uma: no motor e em `docs/DESFAZER.md`.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use nucleo::desfazer::Rota;
use sqlx::PgPool;

use crate::rotas::motor;

/// Guardam dado de clínica e não entram no diário. Cada uma com o porquê.
const FORA_DO_DIARIO: &[(&str, &str)] = &[
    ("adendos", "não se apaga: errou, escreve outro"),
    ("anexo_pedacos", "os bytes do anexo"),
    ("extrato_fechadas", "vai com o fechamento do extrato"),
    ("maquininha_vendas", "vai com o arquivo que a trouxe"),
    ("anexos", "tem volta própria"),
    ("aparelhos_confiaveis", "segredo de acesso"),
    ("caixa_pastas", "vai com o fechamento do mês do caixa, e não muda"),
    ("assinatura_nuvem", "passe curto da sessão: acaba sozinho, e a pessoa autoriza de novo"),
    ("certificados", "o novo retira o anterior, e a chave não vai para o diário"),
    ("exame_itens", "vai com o exame"),
    ("exames", "tem volta própria"),
    ("fator_exigido", "a própria tela liga e desliga"),
    ("fator_passes", "segredo de acesso"),
    ("fator_reservas", "segredo de acesso"),
    ("aparelhos_conhecidos", "só separa a conta de tentativas de cada lugar"),
    ("avisos_da_conta", "o que já se contou à pessoa"),
    ("provas_pendentes", "sai quando a pessoa prova que é ela"),
    ("registros_a_conferir", "é o que a Silvea confere, feito pelo banco"),
    ("fatores", "segredo de acesso"),
    ("estudo_instancias", "imagem recebida não muda: tirar da ficha é do exame inteiro, e volta"),
    ("estudo_pedacos", "os bytes da imagem"),
    ("estudo_series", "vai com o exame de imagem"),
    ("ponte_codigos", "vale dez minutos e uma vez só"),
    ("ponte_pedidos", "só pede uma prova, e a resposta aparece na tela"),
    ("pontes", "chave cortada não volta: pareie de novo"),
    ("importacao_linhas", "a planilha tem volta própria"),
    ("importacoes", "a planilha tem volta própria"),
    ("mudanca_amostra", "a própria tela muda e apaga a resposta"),
    ("mudanca_arquivos", "a mudança tem volta própria"),
    ("mudanca_pedacos", "os bytes que ainda vão ser lidos"),
    ("mudanca_pessoas", "índice da mudança, feito pelo servidor"),
    ("mudancas", "a mudança tem volta própria"),
    ("paciente_codigos", "sai com a mudança que trouxe"),
    ("trazidos", "não se corrige: sai com a mudança que trouxe"),
    ("juncao_linhas", "é o diário da junção"),
    ("juncao_recusas", "a própria tela liga e desliga"),
    ("juncoes", "tem volta própria"),
    ("nota_arquivos", "os arquivos da nota, que saem com ela"),
    ("numeradores", "número dado não volta"),
    ("alimento_usos", "conta de uso, para a busca"),
    ("despensa_palavras", "índice da busca"),
    ("tutor_palavras", "índice da busca"),
    ("vig_exige", "a história do que o aparelho pede, feita pelo banco"),
    ("vig_leituras", "não se apaga: corrige com outra"),
    ("vig_numeros", "número dado não volta"),
    ("recibo_lancamentos", "vai com o recibo"),
    ("papeis", "papel que saiu não muda, só se cancela"),
    ("papel_bytes", "os bytes do papel"),
    ("campanhas", "recolher é a volta"),
    ("clube_adesoes", "tem volta própria: cancelar e reabrir"),
    ("clube_inclui", "vai com o plano, que muda de novo"),
    ("clube_mensalidades", "vai com a adesão"),
    ("clube_pessoas", "tirar e pôr de novo"),
    ("clube_planos", "muda de novo quando quiser"),
    ("clube_usos", "tem volta própria"),
    ("contato_passos", "é a história do contato"),
    ("contatos", "volta na própria ficha"),
    ("origem_gastos", "muda de novo quando quiser"),
    ("origens", "muda de novo quando quiser"),
    ("rotina_vez", "de quem é a vez no relógio das rotinas"),
    ("telas_sala", "liga e desliga na própria lista"),
    ("arcada_versoes", "é a própria história da arcada"),
    ("relacoes_versoes", "é a própria história do mapa, feita pelo banco"),
    ("auditoria", "é o histórico"),
    ("assistente_conversas", "tem volta própria, por 7 dias"),
    ("assistente_jeitos", "é só o jeito da tela: muda de novo ali mesmo"),
    ("assistente_falas", "vai com a conversa, e o que foi feito tem a própria volta"),
    ("casa_marcas", "a palavra do paciente: ele desmarca no mesmo dia"),
    ("checagens", "não se apaga: corrige com outra"),
    ("consentimentos", "não se apaga: vale a última resposta"),
    ("contratos", "é da plataforma"),
    ("entradas", "conta de senha errada"),
    ("gravacao_pedacos", "a conversa se apaga inteira, sem cópia"),
    ("gravacoes", "a conversa se apaga inteira, sem cópia"),
    ("ia_acordos", "cada resposta é uma linha nova, e vale a última"),
    ("ia_pedidos", "é o registro do que a IA fez"),
    ("estoque_lotes", "nasce da entrada, e o saldo sai dos movimentos"),
    ("links", "o novo já fecha o anterior"),
    ("paciente_palavras", "índice de busca, feito pelo banco"),
    ("passo_linhas", "é o diário"),
    ("passo_sobre", "é o diário"),
    ("passos", "é o diário"),
    ("plataforma_historico", "é o histórico da plataforma"),
    ("plataforma_erros_clinicas", "conta de falha, da plataforma"),
    ("plataforma_faturas", "é da plataforma"),
    ("plataforma_registros", "registro de pedido, da plataforma"),
    ("plataforma_uso_dias", "conta de uso, da plataforma"),
    ("plataforma_uso_horas", "conta de uso, da plataforma"),
    ("plataforma_receita", "a conta da Silvea, que não se reescreve"),
    ("plataforma_afazeres", "é da equipe da Silvea"),
    ("plataforma_saude_dias", "conta de uso, da plataforma"),
    ("acessos_juntos", "conta de uso, da plataforma"),
    ("ajuda_chamados", "conversa com a Silvea: resolver e reabrir é na própria tela"),
    ("ajuda_mensagens", "o que a Silvea já leu"),
    (
        "assinatura_aumentos",
        "o preço avisado pela Silvea: quem desiste dele é o painel, e trocar de plano também tira",
    ),
    (
        "assinatura_devolucoes",
        "dinheiro que voltou ao cartão: não se pega de volta, a clínica assina outra vez",
    ),
    ("assinatura_notas", "de quem é a nota da mensalidade: escreve-se por cima em Meu plano"),
    ("assinaturas", "a mensalidade com a Silvea: quem conta como está é o serviço de cobrança"),
    ("registros_de_acesso", "a lei manda guardar por seis meses: é da Silvea, e ninguém na clínica mexe"),
    ("assinatura_mudancas", "a troca de plano: a marcada se desiste em Meu plano, e a paga se troca de novo"),
    ("assinatura_tentativas", "a ida à página de pagamento: sair sem pagar já desfaz"),
    ("cupom_usos", "o cupom guardado para quando assinar: tirar é na mesma tela"),
    ("assinatura_faturas", "o que o serviço de cobrança contou de cada mensalidade"),
    ("pix_banco", "ligar e desligar tem tela própria, e segredo não volta"),
    ("pix_codigos", "nasce e morre com a conta, e quem fecha é o banco"),
    ("ligacoes", "ligar e desligar tem tela própria, e segredo não volta"),
    ("ligacoes_avisos", "segredo e endereço não voltam: faz outro"),
    ("ligacoes_calendarios", "endereço que é segredo não volta: faz outro"),
    ("ligacoes_chaves", "chave cortada não volta: faz outra"),
    ("ligacoes_chegou", "notícia de fora, que não se reescreve"),
    ("ligacoes_contas", "conta de uso das ligações"),
    ("ligacoes_entregas", "fila de avisos: o desfazer dela é a trava de 10 segundos"),
    ("ligacoes_ia_codigos", "código de entrada, que vale uma vez"),
    ("ligacoes_ia_passes", "segredo da IA: corta a chave e entra de novo"),
    ("ligacoes_ia_pedidos", "a fila da IA: o que volta é o que ela mudou, não o pedido"),
    ("ligacoes_pedidos", "evita fazer duas vezes o mesmo pedido"),
    ("ligacoes_registro", "registro do que passou, que não se reescreve"),
    ("limites_clinica", "é da plataforma"),
    ("limites_usos", "conta de uso, da plataforma"),
    ("mensagens_fora", "o andamento do envio, que é do servidor"),
    ("comunicados", "é da plataforma"),
    ("clinica_areas", "é da plataforma: o tipo de sistema se escolhe na venda"),
    ("recursos_clinica", "é da plataforma"),
    ("recursos_pedidos", "é só um recado para a Silvea"),
    ("rdo_fechados", "foto do dia, feita pelo sistema"),
    ("recado_respostas", "tocar de novo já tira"),
    ("regra_versoes", "é a própria história da regra"),
    ("repasse_linhas", "conta do fechamento, que volta inteiro"),
    ("senhas_do_dia", "contador da senha de chegada"),
    ("aceites", "o que se aceitou não se reescreve"),
    ("abertura_visitas", "o caminho de quem abriu a clínica, da plataforma"),
    ("chegada_passes", "segredo de acesso"),
    ("correio", "a fila do e-mail, que se apaga e se refaz sozinha"),
    ("correio_avisos", "a fila dos avisos por e-mail, que se apaga sozinha: o que saiu fica em mandou_email"),
    ("emails_confirmados", "a pessoa prova de novo quando o e-mail muda"),
    ("emails_links", "segredo de acesso, que vence sozinho"),
    ("cartas_links", "só para as cartas dos primeiros dias, e vence sozinho"),
    ("primeiros_passos", "as respostas do primeiro dia: responde de novo na mesma tela"),
    ("primeiros_vistos", "o que a pessoa dispensou da própria tela"),
    ("levar_senhas", "a senha de um arquivo que já saiu: nasce com ele e não muda"),
    ("senhas_provisorias", "some quando a pessoa escolhe a própria"),
    ("sessoes", "quem está dentro agora"),
    ("videos", "abre e encerra na própria consulta, e o sim do paciente não se reescreve"),
    ("video_sinais", "o acerto entre os dois aparelhos, que se apaga sozinho"),
];

/// O próprio desfazer.
const DO_MOTOR: &[&str] = &["/passos/{id}/desfazer", "/passos/{id}/refazer"];

fn arquivos(dir: &Path, sai: &mut Vec<String>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            arquivos(&p, sai);
        } else if p.extension().is_some_and(|x| x == "rs") {
            sai.push(fs::read_to_string(&p).unwrap());
        }
    }
}

/// Os caminhos de um arquivo que aceitam escrita, como `get(a).post(b)`.
fn escritas(fonte: &str) -> Vec<(String, String)> {
    let mut sai = vec![];
    for resto in fonte.split(concat!(".rou", "te(")).skip(1) {
        let Some(resto) = resto.trim_start().strip_prefix('"') else { continue };
        let Some((caminho, resto)) = resto.split_once('"') else { continue };
        let mut fundo = 1;
        let fim = resto
            .find(|c| {
                fundo += i32::from(c == '(') - i32::from(c == ')');
                fundo == 0
            })
            .unwrap_or(resto.len());
        for m in ["post", "put", "patch", "delete"] {
            let achou = resto[..fim]
                .match_indices(&format!("{m}("))
                .any(|(i, _)| !resto[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':'));
            if achou {
                sai.push((m.to_uppercase(), caminho.to_owned()));
            }
        }
    }
    sai
}

fn do_codigo() -> BTreeSet<(String, String)> {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut fontes = vec![];
    // As áreas que o programa atende, como estão no Cargo.toml dele.
    let cargo = fs::read_to_string(raiz.join("silvea/Cargo.toml")).unwrap();
    for c in cargo.lines().filter_map(|l| l.strip_suffix(".workspace = true")) {
        let area = raiz.join("crates").join(c).join("src");
        if c != "apoio" && area.is_dir() {
            arquivos(&area, &mut fontes);
        }
    }
    arquivos(&raiz.join("silvea/src"), &mut fontes);
    let mut l: BTreeSet<_> = fontes.iter().flat_map(|f| escritas(f)).collect();
    // As da API aberta nascem de uma tabela, a mesma do documento dela.
    l.extend(ligacoes::aberta::escritas());
    l.retain(|(_, c)| !DO_MOTOR.contains(&c.as_str()));
    l
}

#[test]
fn acha_as_rotas_de_escrita() {
    let f = r#"@"/a/{id}", get(x::le).put(x::grava))@"/b", get(x::posta))@"/c", post(async || "ok"))"#
        .replace('@', concat!(".rou", "te("));
    assert_eq!(escritas(&f), [("PUT".into(), "/a/{id}".into()), ("POST".to_owned(), "/c".to_owned())]);
    assert!(do_codigo().len() > 90, "{}", do_codigo().len());
}

#[test]
fn toda_rota_de_escrita_diz_como_volta() {
    let m = motor();
    let mut ditas = BTreeMap::new();
    for (metodo, caminho, r) in m.areas.iter().flat_map(|a| a.rotas) {
        let antes = ditas.insert(((*metodo).to_owned(), (*caminho).to_owned()), *r);
        assert!(antes.is_none(), "{metodo} {caminho} aparece duas vezes");
    }
    let codigo = do_codigo();
    let faltam: Vec<_> = codigo.iter().filter(|r| !ditas.contains_key(*r)).collect();
    assert!(
        faltam.is_empty(),
        "rota sem desfazer. Diga na `Area` dela o passo que grava ou por que não volta: {faltam:?}"
    );
    let sobram: Vec<_> = ditas.keys().filter(|r| !codigo.contains(*r)).collect();
    assert!(sobram.is_empty(), "rota que não existe mais: {sobram:?}");

    let mut usadas = BTreeSet::new();
    for r in ditas.values() {
        if let Rota::Passo(acoes) = r {
            for a in *acoes {
                let (alvo, acao) = a.split_once('.').unwrap();
                assert!(m.acao(alvo, acao).is_some(), "{a} não está no motor");
                usadas.insert((*a).to_owned());
            }
        }
    }
    let soltas: Vec<_> = m
        .areas
        .iter()
        .flat_map(|a| a.acoes)
        .map(nucleo::desfazer::Acao::nome)
        .filter(|n| !usadas.contains(n))
        .collect();
    assert!(soltas.is_empty(), "ação que nenhuma rota grava: {soltas:?}");
}

/// O motor acha a rota pelo fim do caminho. Uma que terminasse igual ficaria calada junto, e sem o botão da hora.
#[test]
fn rota_calada_nao_cala_outra() {
    let m = motor();
    let todas: Vec<_> = m.areas.iter().flat_map(|a| a.rotas).collect();
    for (metodo, caminho, _) in todas.iter().filter(|r| matches!(r.2, Rota::Calada(_))) {
        let iguais = todas.iter().filter(|r| r.0 == *metodo && r.1.ends_with(caminho)).count();
        assert_eq!(iguais, 1, "{metodo} {caminho}");
    }
}

#[test]
fn o_documento_tem_cada_acao_e_cada_rota_sem_volta() {
    let doc =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/DESFAZER.md")).unwrap();
    let m = motor();
    let mut faltam = vec![];
    for a in &m.areas {
        faltam
            .extend(a.acoes.iter().map(|x| format!("`{}`", x.nome())).filter(|n| !doc.contains(n.as_str())));
        for (metodo, caminho, r) in a.rotas {
            let n = format!("`{metodo} {caminho}`");
            if !matches!(r, Rota::Passo(_)) && !doc.contains(&n) {
                faltam.push(n);
            }
        }
    }
    assert!(faltam.is_empty(), "falta em docs/DESFAZER.md: {}", faltam.join("\n"));
}

/// A prévia do desfazer conta o que foi feito: toda ação diz quem pode ler. Estas são da equipe inteira, como as rotas delas.
const DA_EQUIPE: &[&str] = &[
    "estoque.entrada",
    "estoque.uso",
    "estoque.perda",
    "estoque.contagem",
    "recado.enviou",
    "tarefa.criou",
    "tarefa.fez",
    "tarefa.reabriu",
    "passagem.passou_o_dia",
    "passagem.recebeu_o_dia",
    "aviso.conferiu_aviso",
    "rdo.anotou",
    "rdo.tirou",
    "rdo.devolveu",
];

#[test]
fn toda_acao_diz_quem_pode_desfazer() {
    let m = motor();
    let soltas: Vec<String> = m
        .areas
        .iter()
        .flat_map(|a| a.acoes)
        .filter(|a| a.exige.is_empty())
        .map(|a| a.nome())
        .filter(|n| !DA_EQUIPE.contains(&n.as_str()))
        .collect();
    assert!(soltas.is_empty(), "sem permissão escrita: {soltas:?}");
}

/// Frase sem cara de sistema: a pessoa lê estas.
#[test]
fn frases_sem_travessao_nem_jargao() {
    for a in motor().areas.iter().flat_map(|a| a.acoes) {
        let nao = a.nao.map(|n| [n.porque, n.no_lugar]).unwrap_or_default();
        for f in [a.titulo].iter().chain(a.fica).chain(&nao) {
            assert!(!f.contains(['\u{2014}', '\u{2013}', '!', '_']), "{f}");
        }
        assert!(a.fica.iter().all(|f| f.ends_with('.')), "{:?}", a.fica);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn toda_tabela_de_clinica_esta_no_diario_ou_diz_por_que_nao(dono: PgPool) {
    let todas: Vec<String> = sqlx::query_scalar(
        "select t.relname::text from pg_class t join pg_attribute a on a.attrelid = t.oid and a.attname = 'clinica_id' \
         where t.relkind in ('r', 'p') and t.relnamespace = 'public'::regnamespace and not a.attisdropped order by 1",
    )
    .fetch_all(&dono)
    .await
    .unwrap();
    let ligadas: Vec<String> =
        sqlx::query_scalar("select tabela from passo_tabelas").fetch_all(&dono).await.unwrap();
    let fora: BTreeSet<_> = FORA_DO_DIARIO.iter().map(|f| f.0).collect();
    let faltam: Vec<_> =
        todas.iter().filter(|t| !ligadas.contains(t) && !fora.contains(t.as_str())).collect();
    assert!(faltam.is_empty(), "tabela sem `captura` e sem motivo para isso: {faltam:?}");
    let duas: Vec<_> = ligadas.iter().filter(|t| fora.contains(t.as_str())).collect();
    assert!(duas.is_empty(), "está no diário e na lista de fora: {duas:?}");
    let m = motor();
    let mudas: Vec<_> = ligadas.iter().filter(|t| m.tabela(t).is_none()).collect();
    assert!(mudas.is_empty(), "tabela sem frase no motor: {mudas:?}");
}
