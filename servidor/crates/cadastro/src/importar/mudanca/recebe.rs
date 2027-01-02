//! Do arquivo aberto para o banco, aos poucos: cada lista vira uma importação, cada linha entra como veio. Quem lê o
//! arquivo é uma linha de fora; aqui só se grava, em levas de uma transação curta.

use std::sync::Arc;

use nucleo::{App, Erro, Resposta, clinica::Clinica, novo_id};
use serde_json::{Value, json};
use sqlx::types::Json as J;
use tokio::sync::{Semaphore, mpsc};
use uuid::Uuid;

use super::{
    abre::{self, Ambiente, Chega, peso},
    classifica::{self, Parecer},
    pedacos::Pedacos,
    tipos,
};

/// Um arquivo por vez em cada servidor: a leitura é o que mais gasta memória aqui.
static LENDO: Semaphore = Semaphore::const_new(1);
const LEVA: usize = 1000;
const LEVA_LETRAS: usize = 3 << 20;
/// Linhas que se olha para dizer o que a lista é.
const AMOSTRA: usize = 200;
const AMOSTRA_LETRAS: usize = 4 << 20;
/// Vezes que se começa a ler o mesmo arquivo. A leitura que não chega ao fim é a que derrubou o servidor, e ela derrubaria
/// de novo.
const LEITURAS_MAX: i16 = 2;
const NAO_CHEGOU_AO_FIM: &str = "A leitura deste arquivo parou no meio duas vezes, e ele não entrou. Divida em partes menores e envie de novo.";
/// O cabeçalho pode vir depois do nome da clínica e do período.
const ESPERA: usize = 15;
const LISTAS_MAX: usize = 300;
const RECUSADOS_MAX: usize = 5000;

pub struct Arquivo {
    pub id: Uuid,
    pub caminho: String,
    pub tamanho: i64,
    pub dentro: bool,
}

/// A lista que está chegando agora.
struct Lista {
    id: Uuid,
    arquivo: String,
    folha: String,
    /// Enquanto não se sabe onde está o cabeçalho, as primeiras linhas esperam.
    espera: Vec<(i32, Vec<String>)>,
    nomes: Option<Vec<String>>,
    /// O que estava escrito antes do cabeçalho.
    acima: Vec<String>,
    amostra: Vec<(i32, Vec<String>)>,
    amostra_letras: usize,
    leva: Vec<(i32, Vec<String>)>,
    letras: usize,
    total: i32,
    /// Em quantas linhas cada coluna tem algo escrito.
    cheias: Vec<u32>,
    aberta: bool,
}

struct Recebe<'a> {
    app: &'a App,
    c: &'a Clinica,
    mudanca: Uuid,
    quem: Uuid,
    arquivo: &'a Arquivo,
    lista: Option<Lista>,
    listas: usize,
    recusados: usize,
    midias: Vec<(String, u64, i32)>,
    total_midias: i32,
    parte_midia: Option<Uuid>,
    pacote: Option<(Uuid, i32, i64)>,
}

/// O banco não guarda a letra nula, e célula de sistema antigo às vezes traz.
fn limpa(l: &mut [String]) {
    for c in l {
        if c.contains(|x: char| x.is_control() && x != '\n') {
            c.retain(|x| !x.is_control() || x == '\n');
        }
    }
}

pub fn encurta(t: &str, n: usize) -> String {
    let k = t.chars().count();
    if k <= n { t.to_owned() } else { t.chars().skip(k - n).collect() }
}

impl Recebe<'_> {
    async fn recebe(&mut self, c: Chega) -> Resposta<()> {
        match c {
            Chega::Lista(arquivo, folha) => {
                self.fecha_lista().await?;
                self.listas += 1;
                if self.listas > LISTAS_MAX {
                    return Err(Erro::invalido(
                        "listas_demais",
                        "O pacote tem listas demais. Divida em partes.",
                    ));
                }
                self.lista = Some(Lista {
                    id: novo_id(),
                    arquivo,
                    folha: folha.chars().take(120).collect(),
                    espera: vec![],
                    nomes: None,
                    acima: vec![],
                    amostra: vec![],
                    amostra_letras: 0,
                    leva: vec![],
                    letras: 0,
                    total: 0,
                    cheias: vec![],
                    aberta: false,
                });
                Ok(())
            }
            Chega::Linhas(linhas) => {
                for (n, mut l) in linhas {
                    limpa(&mut l);
                    if l.iter().all(|c| c.trim().is_empty()) {
                        continue;
                    }
                    let Some(lista) = self.lista.as_mut() else { continue };
                    if lista.nomes.is_none() {
                        lista.espera(n, l);
                    } else {
                        lista.poe(n, l);
                    }
                    if lista.leva.len() >= LEVA || lista.letras >= LEVA_LETRAS {
                        self.grava().await?;
                    }
                }
                Ok(())
            }
            Chega::Midia(caminho, tamanho, i) => {
                self.midias.push((caminho, tamanho, i));
                if self.midias.len() >= LEVA { self.grava_midias().await } else { Ok(()) }
            }
            Chega::Recusado(caminho, porque) => self.recusa(&caminho, &porque).await,
            Chega::Pacote(caminho, tamanho) => {
                let id = novo_id();
                let mut tx = self.app.tx_da_clinica(self.c.id).await?;
                sqlx::query(
                    "insert into mudanca_arquivos (clinica_id, mudanca_id, id, caminho, tamanho, de_id, ordem) \
                     select $1, $2, $3, $4, $5, $6, coalesce(max(ordem), 0) + 1 from mudanca_arquivos where mudanca_id = $2",
                )
                .bind(self.c.id)
                .bind(self.mudanca)
                .bind(id)
                .bind(encurta(&caminho, 400))
                .bind(i64::try_from(tamanho).unwrap_or(1).clamp(1, 2 << 30))
                .bind(self.arquivo.id)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                self.pacote = Some((id, 0, 0));
                Ok(())
            }
            Chega::Pedaco(b) => {
                let Some((id, n, soma)) = &mut self.pacote else { return Ok(()) };
                *soma += b.len() as i64;
                let mut tx = self.app.tx_da_clinica(self.c.id).await?;
                // O tamanho que vale é o que saiu, não o que o pacote de fora dizia.
                sqlx::query(
                    "with p as (insert into mudanca_pedacos (clinica_id, arquivo_id, n, bytes) values ($1, $2, $3, $4)) \
                     update mudanca_arquivos set tamanho = $5 where id = $2",
                )
                .bind(self.c.id)
                .bind(*id)
                .bind(*n)
                .bind(b)
                .bind(*soma)
                .execute(&mut *tx)
                .await?;
                vivo(&mut tx, self.mudanca).await?;
                tx.commit().await?;
                *n += 1;
                Ok(())
            }
        }
    }

    async fn recusa(&mut self, caminho: &str, porque: &str) -> Resposta<()> {
        self.recusados += 1;
        let mut tx = self.app.tx_da_clinica(self.c.id).await?;
        // A lista que já estava entrando deste arquivo sai com ele: metade de uma lista engana mais do que lista nenhuma.
        if let Some(l) = self.lista.take_if(|l| l.arquivo == caminho)
            && l.aberta
        {
            sqlx::query("delete from importacoes where id = $1").bind(l.id).execute(&mut *tx).await?;
        }
        if caminho == self.arquivo.caminho {
            sqlx::query("update mudanca_arquivos set situacao = 'recusado', porque = $2 where id = $1")
                .bind(self.arquivo.id)
                .bind(porque)
                .execute(&mut *tx)
                .await?;
        } else if self.recusados <= RECUSADOS_MAX {
            sqlx::query(
                "insert into mudanca_arquivos (clinica_id, mudanca_id, id, caminho, tamanho, situacao, porque, de_id, ordem) \
                 values ($1, $2, $3, $4, 1, 'recusado', $5, $6, 1000)",
            )
            .bind(self.c.id)
            .bind(self.mudanca)
            .bind(novo_id())
            .bind(encurta(caminho, 400))
            .bind(porque)
            .bind(self.arquivo.id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn grava(&mut self) -> Resposta<()> {
        let Some(l) = self.lista.as_mut().filter(|l| !l.leva.is_empty()) else { return Ok(()) };
        let mut tx = self.app.tx_da_clinica(self.c.id).await?;
        if !l.aberta {
            sqlx::query(
                "insert into importacoes (clinica_id, id, tipo, arquivo, folha, situacao, colunas, total, criada_por, mudanca_id, origem, ordem) \
                 values ($1, $2, 'fora', $3, $4, 'recebendo', '[]', 0, $5, $6, $7, 99)",
            )
            .bind(self.c.id)
            .bind(l.id)
            .bind(encurta(&l.arquivo, 160))
            .bind(&l.folha)
            .bind(self.quem)
            .bind(self.mudanca)
            .bind(self.arquivo.id)
            .execute(&mut *tx)
            .await?;
            l.aberta = true;
        }
        let (n, c): (Vec<i32>, Vec<Value>) =
            std::mem::take(&mut l.leva).into_iter().map(|(n, c)| (n, json!(c))).unzip();
        l.letras = 0;
        sqlx::query(
            "insert into importacao_linhas (clinica_id, importacao_id, n, celulas) select $1, $2, * from unnest($3::int[], $4::jsonb[]) \
             on conflict do nothing",
        )
        .bind(self.c.id)
        .bind(l.id)
        .bind(&n)
        .bind(c)
        .execute(&mut *tx)
        .await?;
        sqlx::query("update importacoes set total = $2 where id = $1")
            .bind(l.id)
            .bind(l.total)
            .execute(&mut *tx)
            .await?;
        vivo(&mut tx, self.mudanca).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn fecha_lista(&mut self) -> Resposta<()> {
        if let Some(l) = self.lista.as_mut()
            && l.nomes.is_none()
        {
            l.acha_cabecalho();
        }
        self.grava().await?;
        let Some(l) = self.lista.take() else { return Ok(()) };
        if !l.aberta {
            return Ok(());
        }
        let (caminho, folha) = (l.arquivo.clone(), l.folha.clone());
        let (nomes, amostra, acima) = (l.nomes.unwrap_or_default(), l.amostra, l.acima);
        let mut p: Parecer =
            tokio::task::spawn_blocking(move || classifica::olha(&caminho, &folha, nomes, &amostra))
                .await
                .map_err(|e| Erro::Interno(e.to_string()))?;
        for (c, n) in p.colunas.iter_mut().zip(&l.cheias) {
            c.cheias = *n;
        }
        let mut tx = self.app.tx_da_clinica(self.c.id).await?;
        sqlx::query(
            "update importacoes set tipo = $2, ordem = $3, certeza = $4, colunas = $5, situacao = 'lida', prova = jsonb_build_object('sistema', $6::text), acima = $7 \
             where id = $1",
        )
        .bind(l.id)
        .bind(p.tipo)
        .bind(tipos::ordem(p.tipo))
        .bind(p.certeza)
        .bind(J(&p.colunas))
        .bind(p.sistema)
        .bind(J(&acima))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// As fotos e os PDF de um pacote são uma lista; os soltos, outra, a mesma para todos.
    async fn grava_midias(&mut self) -> Resposta<()> {
        if self.midias.is_empty() {
            return Ok(());
        }
        let soltas = self.midias[0].2 < 0;
        let mut tx = self.app.tx_da_clinica(self.c.id).await?;
        if self.parte_midia.is_none() && soltas {
            let ja: Option<(Uuid, i32)> = sqlx::query_as(
                "select id, total from importacoes where mudanca_id = $1 and tipo = 'arquivos' and origem is null for update",
            )
            .bind(self.mudanca)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some((id, total)) = ja {
                (self.parte_midia, self.total_midias) = (Some(id), total);
            }
        }
        let id = match self.parte_midia {
            Some(id) => id,
            None => {
                let id = novo_id();
                sqlx::query(
                    "insert into importacoes (clinica_id, id, tipo, arquivo, situacao, colunas, total, criada_por, mudanca_id, origem, ordem) \
                     values ($1, $2, 'arquivos', $3, 'lida', '[]', 0, $4, $5, $6, $7)",
                )
                .bind(self.c.id)
                .bind(id)
                .bind(if soltas { "Fotos e PDF".to_owned() } else { encurta(&self.arquivo.caminho, 160) })
                .bind(self.quem)
                .bind(self.mudanca)
                .bind((!soltas).then_some(self.arquivo.id))
                .bind(tipos::ordem("arquivos"))
                .execute(&mut *tx)
                .await?;
                self.parte_midia = Some(id);
                id
            }
        };
        let l = std::mem::take(&mut self.midias);
        let n: Vec<i32> = (1..=i32::try_from(l.len()).unwrap_or(0)).map(|i| self.total_midias + i).collect();
        self.total_midias += i32::try_from(l.len()).unwrap_or(0);
        let valores: Vec<i64> = l.iter().map(|m| i64::try_from(m.1).unwrap_or(0)).collect();
        let c: Vec<Value> = l
            .iter()
            .map(|(c, t, i)| json!([c, t.to_string(), self.arquivo.id.to_string(), i.to_string()]))
            .collect();
        sqlx::query(
            "insert into importacao_linhas (clinica_id, importacao_id, n, celulas, valor) select $1, $2, * from unnest($3::int[], $4::jsonb[], $5::bigint[])",
        )
        .bind(self.c.id)
        .bind(id)
        .bind(n)
        .bind(c)
        .bind(valores)
        .execute(&mut *tx)
        .await?;
        sqlx::query("update importacoes set total = $2 where id = $1")
            .bind(id)
            .bind(self.total_midias)
            .execute(&mut *tx)
            .await?;
        vivo(&mut tx, self.mudanca).await?;
        if soltas {
            // Na mesma transação: se o servidor cair entre uma coisa e outra, a foto não entra duas vezes na lista.
            lido(&mut tx, self.arquivo.id).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

impl Lista {
    fn espera(&mut self, n: i32, l: Vec<String>) {
        self.letras += peso(&l);
        self.espera.push((n, l));
        // A linha 0 é o cabeçalho que a própria Silvea montou, de um JSON ou de um calendário. E linha enorme não espera
        // pelas outras: quinze delas não cabem na memória.
        if self.espera.len() >= ESPERA || self.letras >= LEVA_LETRAS || self.espera[0].0 == 0 {
            self.acha_cabecalho();
        }
    }

    fn acha_cabecalho(&mut self) {
        self.letras = 0;
        let espera = std::mem::take(&mut self.espera);
        let montado = espera.first().is_some_and(|l| l.0 == 0);
        let i = if montado { Some(0) } else { classifica::cabecalho(&espera) };
        let largura = espera.iter().map(|l| l.1.len()).max().unwrap_or(0);
        let (mut nomes, sai) = match i {
            Some(0) if montado => (espera[0].1.clone(), 1),
            Some(i) => {
                let c = classifica::nomes(&espera, i);
                self.acima = c.acima;
                (c.nomes, c.sai)
            }
            None => ((1..=largura).map(|n| format!("Coluna {n}")).collect(), 0),
        };
        while nomes.last().is_some_and(|n| n.trim().is_empty()) && i.is_some() {
            nomes.pop();
        }
        for (k, n) in nomes.iter_mut().enumerate() {
            if n.trim().is_empty() {
                *n = format!("Coluna {}", k + 1);
            }
        }
        self.nomes = Some(nomes);
        for (n, l) in espera.into_iter().skip(sai) {
            self.poe(n, l);
        }
    }

    fn poe(&mut self, n: i32, l: Vec<String>) {
        // Relatório de muitas páginas repete o cabeçalho em cada uma.
        if self.nomes.as_ref().is_some_and(|c| l.len() >= c.len() && c.len() > 1 && l[..c.len()] == c[..]) {
            return;
        }
        self.total += 1;
        self.cheias.resize(self.cheias.len().max(l.len()), 0);
        for (n, _) in self.cheias.iter_mut().zip(&l).filter(|(_, v)| !v.is_empty()) {
            *n += 1;
        }
        self.letras += peso(&l);
        if self.amostra.len() < AMOSTRA && self.amostra_letras < AMOSTRA_LETRAS {
            let curta = |c: &String| if c.len() > 2000 { c.chars().take(500).collect() } else { c.clone() };
            let curtas: Vec<String> = l.iter().map(curta).collect();
            self.amostra_letras += peso(&curtas);
            self.amostra.push((n, curtas));
        }
        self.leva.push((n, l));
    }
}

pub async fn vivo(tx: &mut nucleo::banco::Tx, mudanca: Uuid) -> Resposta<()> {
    sqlx::query("update mudancas set vivo_em = now() where id = $1").bind(mudanca).execute(&mut **tx).await?;
    Ok(())
}
async fn lido(tx: &mut nucleo::banco::Tx, arquivo: Uuid) -> Resposta<()> {
    sqlx::query("update mudanca_arquivos set situacao = 'lido' where id = $1 and situacao = 'chegando'")
        .bind(arquivo)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn arquivo(app: &App, c: &Arc<Clinica>, mudanca: Uuid, quem: Uuid, a: &Arquivo) -> Resposta<()> {
    let _vaga = LENDO.acquire().await.map_err(|e| Erro::Interno(e.to_string()))?;
    let r = le(app, c, mudanca, quem, a).await;
    if r.is_err() {
        // Quem falhou foi o banco ou a rede, e o servidor está de pé: esta não conta.
        let mut tx = app.tx_da_clinica(c.id).await?;
        sqlx::query("update mudanca_arquivos set leituras = greatest(leituras - 1, 0) where id = $1")
            .bind(a.id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    r
}

async fn le(app: &App, c: &Arc<Clinica>, mudanca: Uuid, quem: Uuid, a: &Arquivo) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(c.id).await?;
    vivo(&mut tx, mudanca).await?;
    let leituras: Option<i16> = sqlx::query_scalar(
        "update mudanca_arquivos set leituras = leituras + 1 where id = $1 and situacao = 'chegando' returning leituras",
    )
    .bind(a.id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(leituras) = leituras else { return Ok(()) };
    // Se o servidor caiu no meio deste arquivo, ele começa de novo do zero.
    sqlx::query("delete from importacoes where mudanca_id = $1 and origem = $2")
        .bind(mudanca)
        .bind(a.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from mudanca_arquivos where de_id = $1").bind(a.id).execute(&mut *tx).await?;
    if leituras > LEITURAS_MAX {
        sqlx::query("update mudanca_arquivos set situacao = 'recusado', porque = $2 where id = $1")
            .bind(a.id)
            .bind(NAO_CHEGOU_AO_FIM)
            .execute(&mut *tx)
            .await?;
        sqlx::query("delete from mudanca_pedacos where arquivo_id = $1").bind(a.id).execute(&mut *tx).await?;
        return Ok(tx.commit().await?);
    }
    let (fuso, hoje): (i32, time::Date) = sqlx::query_as(
        "select extract(epoch from (now() at time zone $1) - (now() at time zone 'UTC'))::int, (now() at time zone $1)::date",
    )
    .bind(&c.fuso)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    let (manda, mut chega) = mpsc::channel(4);
    let leitor = Pedacos::novo(app.clone(), c.id, a.id, u64::try_from(a.tamanho).unwrap_or(0));
    let (caminho, tamanho) = (a.caminho.clone(), u64::try_from(a.tamanho).unwrap_or(0));
    let ambiente = Ambiente { fuso: i64::from(fuso / 60), hoje, dentro: a.dentro };
    let leitura = tokio::task::spawn_blocking(move || {
        abre::abre(leitor, &caminho, tamanho, &ambiente, &mut |c| {
            // Quem recebe parou: não adianta continuar lendo.
            manda.blocking_send(c).map_err(|_| Erro::Interno("a leitura parou".into()))
        })
    });
    let mut r = Recebe {
        app,
        c,
        mudanca,
        quem,
        arquivo: a,
        lista: None,
        listas: 0,
        recusados: 0,
        midias: vec![],
        total_midias: 0,
        parte_midia: None,
        pacote: None,
    };
    let mut parou = None;
    while let Some(c) = chega.recv().await {
        if let Err(e) = r.recebe(c).await {
            parou = Some(e);
            break;
        }
    }
    drop(chega);
    let lida = leitura.await.map_err(|e| Erro::Interno(e.to_string()))?;
    match parou {
        // Listas demais: é do arquivo, e a pessoa precisa saber.
        Some(Erro::Invalido { mensagem, .. }) => {
            let mut tx = app.tx_da_clinica(c.id).await?;
            sqlx::query("delete from importacoes where mudanca_id = $1 and origem = $2")
                .bind(mudanca)
                .bind(a.id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            r.lista = None;
            r.midias.clear();
            r.recusa(&a.caminho, &mensagem).await?;
        }
        Some(e) => return Err(e),
        None => lida?,
    }
    r.fecha_lista().await?;
    r.grava_midias().await?;
    let com_midia = r.parte_midia.is_some();
    let mut tx = app.tx_da_clinica(c.id).await?;
    lido(&mut tx, a.id).await?;
    if !com_midia {
        // Só a foto e o PDF ainda vão ser lidos daqui, quando entrarem.
        sqlx::query("delete from mudanca_pedacos where arquivo_id = $1").bind(a.id).execute(&mut *tx).await?;
    }
    vivo(&mut tx, mudanca).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn linha_enorme_nao_espera_pelo_cabecalho() {
        let mut l = Lista {
            id: Uuid::nil(),
            arquivo: String::new(),
            folha: String::new(),
            espera: vec![],
            nomes: None,
            acima: vec![],
            amostra: vec![],
            amostra_letras: 0,
            leva: vec![],
            letras: 0,
            total: 0,
            cheias: vec![],
            aberta: false,
        };
        for n in 1..3 {
            l.espera(n, vec!["Nome".into(), "CPF".into()]);
        }
        assert!(l.nomes.is_none());
        l.espera(3, vec!["a".repeat(LEVA_LETRAS)]);
        assert!(l.nomes.is_some() && l.espera.is_empty());
        assert!(l.letras >= LEVA_LETRAS, "a leva sai logo");
    }
}
