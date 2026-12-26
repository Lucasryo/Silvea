//! Pix sem provedor: a clínica diz a chave dela e cada cobrança vira um código com valor (BR Code do Banco Central,
//! o mesmo do "copia e cola"). O dinheiro cai direto na conta da clínica. Quem confirma que caiu é uma pessoa, ou o banco
//! da clínica, quando ela o ligou (`banco`).

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    registros::{cnpj_certo, cpf_certo},
    sessao::Quem,
};
use qrcodegen::{QrCode, QrCodeEcc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    balcao, banco, caixa,
    tipos::{Dia, com_historico, escrita},
};

#[derive(Serialize, sqlx::FromRow)]
pub struct Recebe {
    tipo: String,
    chave: String,
    nome: String,
    cidade: String,
    versao: i32,
}

#[derive(Deserialize)]
pub struct Troca {
    /// 0 quando ainda não há chave.
    versao: i32,
    tipo: String,
    chave: String,
    nome: String,
    cidade: String,
    pin: Option<String>,
}

fn ruim(diz: &'static str) -> Erro {
    Erro::invalido("pix_invalido", diz)
}

/// A chave do jeito que o Banco Central guarda. O que a pessoa cola vem com ponto, traço e espaço.
fn chave(tipo: &str, t: &str) -> Resposta<String> {
    let t = t.trim();
    let numeros = || t.chars().filter(char::is_ascii_digit).collect::<String>();
    match tipo {
        "cpf" => Some(numeros()).filter(|c| cpf_certo(c)).ok_or_else(|| ruim("Este CPF não confere.")),
        "cnpj" => {
            Some(t.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_uppercase())
                .filter(|c| cnpj_certo(c))
                .ok_or_else(|| ruim("Este CNPJ não confere."))
        }
        "telefone" => {
            let n = numeros();
            let n = if n.len() > 11 { n.strip_prefix("55").unwrap_or(&n).to_owned() } else { n };
            if (10..=11).contains(&n.len()) && !n.starts_with('0') {
                Ok(format!("+55{n}"))
            } else {
                Err(ruim("Telefone com DDD, como 11 90000-0000."))
            }
        }
        "email" => {
            let e = t.to_lowercase();
            let certo = e.len() <= 77
                && e.is_ascii()
                && !e.contains(char::is_whitespace)
                && e.split_once('@')
                    .is_some_and(|(a, d)| !a.is_empty() && d.contains('.') && !d.contains('@'));
            if certo { Ok(e) } else { Err(ruim("Confira o e-mail da chave.")) }
        }
        "aleatoria" => t
            .parse::<Uuid>()
            .map(|u| u.to_string())
            .map_err(|_| ruim("A chave aleatória tem 32 letras e números. Copie do aplicativo do banco.")),
        _ => Err(ruim("Escolha o tipo da chave.")),
    }
}

/// O aplicativo do banco só mostra letra sem acento, e com tamanho certo.
pub fn simples(t: &str, maior: usize) -> String {
    let limpo: String = t
        .chars()
        .filter_map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => Some('a'),
            'é' | 'ê' | 'è' | 'ë' => Some('e'),
            'í' | 'ì' | 'î' | 'ï' => Some('i'),
            'ó' | 'ô' | 'õ' | 'ò' | 'ö' => Some('o'),
            'ú' | 'ü' | 'ù' | 'û' => Some('u'),
            'ç' => Some('c'),
            'ñ' => Some('n'),
            'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => Some('A'),
            'É' | 'Ê' | 'È' | 'Ë' => Some('E'),
            'Í' | 'Ì' | 'Î' | 'Ï' => Some('I'),
            'Ó' | 'Ô' | 'Õ' | 'Ò' | 'Ö' => Some('O'),
            'Ú' | 'Ü' | 'Ù' | 'Û' => Some('U'),
            'Ç' => Some('C'),
            'Ñ' => Some('N'),
            c if c.is_ascii_alphanumeric() || " .-".contains(c) => Some(c),
            c if c.is_whitespace() => Some(' '),
            _ => None,
        })
        .collect();
    let junto = limpo.split_whitespace().collect::<Vec<_>>().join(" ");
    junto.chars().take(maior).collect::<String>().trim_end().to_owned()
}

/// Um campo do código: número, tamanho e conteúdo. Tudo aqui é ASCII, e nada passa de 99.
fn campo(id: &str, v: &str) -> String {
    format!("{id}{:02}{v}", v.len())
}

/// A conta de conferência do código (CRC-16, a do padrão EMV).
fn conta(t: &str) -> u16 {
    t.bytes().fold(0xFFFF, |mut c, b| {
        c ^= u16::from(b) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 == 0 { c << 1 } else { (c << 1) ^ 0x1021 };
        }
        c
    })
}

/// O número da cobrança em até 25 letras e números. Volta no extrato e diz de quem é o dinheiro.
pub fn marca(id: Uuid) -> String {
    let mut n = id.as_u128();
    let mut v = Vec::with_capacity(25);
    while n > 0 {
        // O resto por 36 cabe em um byte.
        #[allow(clippy::cast_possible_truncation)]
        let d = (n % 36) as u8;
        v.push(char::from(if d < 10 { b'0' + d } else { b'A' + d - 10 }));
        n /= 36;
    }
    v.iter().rev().collect()
}

fn codigo(r: &Recebe, centavos: i64, id: Uuid) -> String {
    let conta_da_clinica = campo("00", "br.gov.bcb.pix") + &campo("01", &r.chave);
    let mut t = [
        campo("00", "01"),
        campo("26", &conta_da_clinica),
        campo("52", "0000"),
        campo("53", "986"),
        campo("54", &format!("{}.{:02}", centavos / 100, centavos % 100)),
        campo("58", "BR"),
        campo("59", &r.nome),
        campo("60", &r.cidade),
        campo("62", &campo("05", &marca(id))),
    ]
    .concat();
    t.push_str("6304");
    let c = conta(&t);
    t + &format!("{c:04X}")
}

/// O código de uma cobrança que mora no banco: ele leva o lugar dela, e o aplicativo de quem paga busca o valor lá.
pub fn de_um_lugar(lugar: &str, nome: &str, cidade: &str) -> Option<String> {
    let lugar = lugar.trim_start_matches("https://");
    if lugar.is_empty() || lugar.len() > 77 || !lugar.bytes().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    let mut t = [
        campo("00", "01"),
        campo("01", "12"),
        campo("26", &(campo("00", "br.gov.bcb.pix") + &campo("25", lugar))),
        campo("52", "0000"),
        campo("53", "986"),
        campo("58", "BR"),
        campo("59", nome),
        campo("60", cidade),
        campo("62", &campo("05", "***")),
    ]
    .concat();
    t.push_str("6304");
    let c = conta(&t);
    Some(t + &format!("{c:04X}"))
}

/// O Pix de uma conta para a tela.
fn para_a_tela(codigo: &str, nome: &str, sozinho: bool) -> Resposta<Value> {
    Ok(json!({ "qr": desenho(codigo)?, "codigo": codigo, "nome": nome, "sozinho": sozinho }))
}

/// O Pix de uma conta, com o que já se tem: o código que nasceu no banco, ou o da chave onde o banco só deixa ler. Se ele
/// ainda precisa nascer, volta só `{conta}`, e quem chama completa depois de fechar a transação.
async fn da_conta(tx: &mut Tx, casa: &Recebe, id: Uuid, valor: i64) -> Resposta<Value> {
    let vivo = banco::esquenta(tx).await?;
    if vivo.cria {
        return match banco::pronto(tx, id, valor).await? {
            Some((_, c)) => para_a_tela(&c, &casa.nome, vivo.bem),
            None => Ok(json!({ "conta": id })),
        };
    }
    para_a_tela(&codigo(casa, valor, id), &casa.nome, vivo.bem && vivo.ve_da_chave)
}

/// Busca no banco o código que faltou em `v["pix"]`. Se ele não der, vale o da chave da clínica: ninguém deixa de pagar, só
/// que aí uma pessoa confere. Sem transação aberta.
///
/// # Errors
/// Banco de dados fora do ar.
pub async fn completa(app: &App, clinica: Uuid, v: &mut Value) -> Resposta<()> {
    let Some(id) = banco::espera(v) else { return Ok(()) };
    let veio = banco::gera(app, clinica, id).await?;
    let mut tx = app.tx_da_clinica(clinica).await?;
    let casa = da_casa(&mut tx).await?;
    let valor: Option<i64> =
        sqlx::query_scalar("select valor from lancamentos where id = $1 and situacao = 'previsto'")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    tx.commit().await?;
    v["pix"] = match (casa, valor, veio) {
        (Some(casa), _, banco::Nasceu::Sim(_, c)) => para_a_tela(&c, &casa.nome, true)?,
        (Some(casa), Some(valor), _) => para_a_tela(&codigo(&casa, valor, id), &casa.nome, false)?,
        _ => Value::Null,
    };
    Ok(())
}

/// O desenho do QR em um traço só, para a tela pintar do tamanho que quiser.
fn desenho(t: &str) -> Resposta<Value> {
    use std::fmt::Write as _;
    let q = QrCode::encode_text(t, QrCodeEcc::Medium).map_err(|e| Erro::Interno(format!("qr: {e:?}")))?;
    let lado = q.size();
    let mut d = String::new();
    for y in 0..lado {
        let mut x = 0;
        while x < lado {
            let comeco = x;
            while x < lado && q.get_module(x, y) {
                x += 1;
            }
            if x > comeco {
                let n = x - comeco;
                let _ = write!(d, "M{comeco} {y}h{n}v1h-{n}z");
            }
            x += 1;
        }
    }
    Ok(json!({ "lado": lado, "traco": d }))
}

/// `GET /pix`: a chave da clínica, ou nulo.
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Option<Recebe>>> {
    balcao::exige(&s).or_else(|_| s.exige(Permissao::ConfigurarFaturamento))?;
    let mut tx = app.tx(&s).await?;
    let r = sqlx::query_as("select tipo, chave, nome, cidade, versao from pix_recebe")
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(r))
}

/// `PUT /pix`: liga ou troca a chave.
pub async fn troca(State(app): State<App>, Quem(s): Quem, Corpo(e): Corpo<Troca>) -> Resposta<Json<Recebe>> {
    s.exige(Permissao::ConfigurarFaturamento)?;
    let r = Recebe {
        chave: chave(&e.tipo, &e.chave)?,
        nome: simples(&e.nome, 25),
        cidade: simples(&e.cidade, 15),
        tipo: e.tipo,
        versao: e.versao + 1,
    };
    if r.nome.len() < 2 || r.cidade.len() < 2 {
        return Err(ruim("Diga o nome de quem recebe e a cidade."));
    }
    let pin = e.pin.ok_or_else(|| Erro::invalido("falta_pin", "Trocar a chave Pix pede o PIN."))?;
    app.exige_pin(&s, &pin).await?;
    let sql = if e.versao == 0 {
        concat!(
            "with n as (insert into pix_recebe (clinica_id, tipo, chave, nome, cidade) values ($1, $3, $4, $5, $6) \
                on conflict do nothing returning chave, versao), \
               m as (select $1::uuid as id, n.versao, jsonb_build_object('de', null, 'para', n.chave) as detalhe \
                 from n where $7::int = 0)",
            com_historico!("trocou_pix", "clinica")
        )
    } else {
        concat!(
            "with o as (select chave from pix_recebe where versao = $7), \
               n as (update pix_recebe p set tipo = $3, chave = $4, nome = $5, cidade = $6, versao = p.versao + 1 \
                 from o where p.versao = $7 returning p.chave, p.versao, o.chave as de), \
               m as (select $1::uuid as id, n.versao, jsonb_build_object('de', n.de, 'para', n.chave) as detalhe from n)",
            com_historico!("trocou_pix", "clinica")
        )
    };
    let mut tx = app.tx(&s).await?;
    escrita(sql, &s)
        .bind(&r.tipo)
        .bind(&r.chave)
        .bind(&r.nome)
        .bind(&r.cidade)
        .bind(e.versao)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::VersaoAntiga)?;
    tx.commit().await?;
    Ok(Json(r))
}

/// `GET /caixa/{id}/pix`: o código desta cobrança, com o valor e o número dela dentro.
pub async fn cobra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    balcao::exige(&s)?;
    let ligado = banco::ligado(&app, s.clinica.id).await?;
    let mut tx = app.tx(&s).await?;
    let l = caixa::le(&mut tx, &s.clinica.fuso, id).await?;
    if !s.permissoes.tem(Permissao::EditarFinanceiro) && !l.do_balcao() {
        return Err(Erro::SemAcesso);
    }
    let r: Option<Recebe> = sqlx::query_as("select tipo, chave, nome, cidade, versao from pix_recebe")
        .fetch_optional(&mut *tx)
        .await?;
    let aberta = l.tipo == "entrada" && l.situacao == "previsto";
    let vivo = if ligado && aberta { banco::esquenta(&mut tx).await? } else { banco::Vivo::default() };
    tx.commit().await?;
    // A tela que mostra o código pergunta de novo quando a conta muda: é assim que ela sabe que caiu.
    if l.tipo == "entrada" && l.situacao == "confirmado" {
        return Err(Erro::conflito("ja_entrou", "Esta conta já foi paga."));
    }
    if !aberta {
        return Err(Erro::conflito("passo_invalido", "Só se cobra o que ainda não entrou."));
    }
    let r = r.ok_or_else(|| Erro::conflito("sem_pix", "A clínica ainda não cadastrou a chave Pix."))?;
    let nasceu = if vivo.cria { banco::gera(&app, s.clinica.id, id).await? } else { banco::Nasceu::Dispensa };
    let (mut v, marca, porque) = match nasceu {
        banco::Nasceu::Sim(n, c) => (para_a_tela(&c, &r.nome, vivo.bem)?, n.simple().to_string(), None),
        n => {
            let c = codigo(&r, l.valor, id);
            let porque = if let banco::Nasceu::Nao(p) = n { Some(p) } else { None };
            let sozinho = vivo.bem && vivo.ve_da_chave;
            (para_a_tela(&c, &r.nome, sozinho)?, marca(id), porque.filter(|_| !sozinho))
        }
    };
    v["valor"] = json!(l.valor);
    v["marca"] = json!(marca);
    v["porque"] = json!(porque);
    Ok(Json(v))
}

/// A próxima parcela aberta de um orçamento fechado, com o Pix pronto. É o que o paciente vê no celular dele.
/// Sem chave cadastrada vai só o valor e o dia: a clínica combina como recebe. Quem chama passa por `completa` depois.
///
/// # Errors
/// Banco fora do ar.
pub async fn da_vez(tx: &mut Tx, orcamento: Uuid) -> Resposta<Option<Value>> {
    let l = sqlx::query_as::<_, (Uuid, i64, Dia, Option<i16>, Option<i16>, bool)>(
        "select id, valor, vence_em, parcela, parcelas, resto_de is not null from lancamentos \
         where orcamento_id = $1 and tipo = 'entrada' and situacao = 'previsto' order by vence_em, parcela, id limit 1",
    )
    .bind(orcamento)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((id, valor, vence_em, parcela, parcelas, resto)) = l else { return Ok(None) };
    let pix = match da_casa(tx).await? {
        Some(r) => da_conta(tx, &r, id, valor).await?,
        None => Value::Null,
    };
    Ok(Some(
        json!({ "valor": valor, "vence_em": vence_em, "parcela": parcela, "parcelas": parcelas, "resto": resto, "pix": pix }),
    ))
}

/// O que a visita tem para pagar pelo celular. Só a particular: convênio e pacote já têm quem pague.
struct NoCelular {
    /// A cobrança que já existe, com o dia em que vence.
    aberta: Option<(Uuid, i64)>,
    /// Sem cobrança ainda: o preço da tabela ou o que foi feito na visita.
    nova: Option<(i64, Vec<Uuid>)>,
    pago: i64,
}

fn no_celular(v: &Value) -> NoCelular {
    let lista = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let id = |l: &Value| l["id"].as_str().and_then(|t| Uuid::parse_str(t).ok());
    let daqui = |l: &Value| l["daqui"] == true;
    let valor = |l: &Value| l["valor"].as_i64().unwrap_or(0);
    let aberta = lista("abertas").iter().find(|l| daqui(l)).and_then(|l| Some((id(l)?, valor(l))));
    let recebidas = lista("recebidas");
    let pago =
        recebidas.iter().filter(|l| daqui(l)).map(|l| valor(l) - l["devolvido"].as_i64().unwrap_or(0)).sum();
    let feitos = lista("feitos");
    let soma: i64 = feitos.iter().map(valor).sum();
    let nova = if soma > 0 {
        Some((soma, feitos.iter().filter_map(id).collect()))
    } else {
        v["preco"].as_i64().filter(|_| v["convenio"].is_null()).map(|p| (p, vec![]))
    };
    NoCelular { nova: nova.filter(|_| aberta.is_none()), aberta, pago }
}

async fn da_casa(tx: &mut Tx) -> Resposta<Option<Recebe>> {
    Ok(sqlx::query_as("select tipo, chave, nome, cidade, versao from pix_recebe")
        .fetch_optional(&mut **tx)
        .await?)
}

/// A conta desta visita para o celular do paciente: `{valor, pago, pix}`. `pix` só existe depois que ele pede para
/// pagar, porque é aí que a cobrança nasce. Nulo quando não há o que pagar por ali, ou a clínica não tem chave.
///
/// # Errors
/// Banco fora do ar.
pub async fn da_visita(tx: &mut Tx, fuso: &str, compromisso: Uuid) -> Resposta<Option<Value>> {
    let mut v = a_da_visita(tx, fuso, compromisso).await?;
    // Quem só abriu a página não faz nascer cobrança no banco: o código vem quando a pessoa toca em pagar.
    if let Some(v) = v.as_mut().filter(|v| banco::espera(v).is_some()) {
        v["pix"] = Value::Null;
    }
    Ok(v)
}

async fn a_da_visita(tx: &mut Tx, fuso: &str, compromisso: Uuid) -> Resposta<Option<Value>> {
    let Some(casa) = da_casa(tx).await? else { return Ok(None) };
    let Some(v) = balcao::da_visita(tx, fuso, compromisso).await? else { return Ok(None) };
    let c = no_celular(&v);
    let mut r = match (&c.aberta, &c.nova) {
        (Some((id, valor)), _) => {
            let pix = da_conta(tx, &casa, *id, *valor).await?;
            Some(json!({ "valor": valor, "pago": false, "pix": pix }))
        }
        (None, Some((valor, _))) => Some(json!({ "valor": valor, "pago": false, "pix": null })),
        (None, None) if c.pago > 0 => Some(json!({ "valor": c.pago, "pago": true, "pix": null })),
        _ => None,
    };
    if let Some(a) = &mut r {
        // Pagou a menos: a conta de agora é só o que falta. Pagou a mais: o que sobrou é da pessoa.
        if a["pago"] == false && c.pago > 0 {
            a["entrou"] = json!(c.pago);
        }
        if a["pago"] == true && v["credito"].as_i64().is_some_and(|k| k > 0) {
            a["credito"] = v["credito"].clone();
        }
    }
    Ok(r)
}

/// "Pagar agora", do celular: a cobrança nasce com o preço da clínica, nunca com um valor vindo de fora. Tocar de novo
/// acha a mesma. `criou` é quem fez o link: é a pessoa da equipe que responde pelo lançamento. Quem chama passa por
/// `completa` depois de fechar a transação.
///
/// # Errors
/// `nada_a_pagar` quando não há conta por ali.
pub async fn paga_a_visita(
    tx: &mut Tx,
    clinica: Uuid,
    fuso: &str,
    compromisso: Uuid,
    criou: Uuid,
) -> Resposta<Value> {
    let nada = || Erro::conflito("nada_a_pagar", "Não há nada a pagar por aqui agora. Fale com a clínica.");
    // Trava antes de olhar: dois toques juntos, ou o balcão no mesmo instante, não cobram duas vezes.
    sqlx::query("select 1 from compromissos where id = $1 for no key update")
        .bind(compromisso)
        .execute(&mut **tx)
        .await?;
    if da_casa(tx).await?.is_none() {
        return Err(nada());
    }
    let v = balcao::da_visita(tx, fuso, compromisso).await?.ok_or_else(nada)?;
    let c = no_celular(&v);
    if c.aberta.is_none() {
        let (valor, feitos) = c.nova.ok_or_else(nada)?;
        let id = nucleo::novo_id();
        sqlx::query(
            "with m as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, \
                          paciente_id, compromisso_id, criado_por) \
                        select $1, $2, 'entrada', t.nome, 'atendimentos', $3, h.hoje, h.hoje, c.paciente_id, c.id, $4 \
                        from compromissos c join tipos_atendimento t on t.id = c.tipo_id, \
                          (select (now() at time zone $5)::date as hoje) h where c.id = $6 returning id, versao), \
               h as (insert into auditoria (clinica_id, id, acao, alvo, alvo_id, detalhe) \
                 select $1, id_em_ordem(), 'lancou', 'caixa', m.id, jsonb_build_object('por', 'celular', 'valor', $3::bigint) from m) \
             select avisa('caixa', m.id, m.versao) from m",
        )
        .bind(clinica)
        .bind(id)
        .bind(valor)
        .bind(criou)
        .bind(fuso)
        .bind(compromisso)
        .execute(&mut **tx)
        .await?;
        if !feitos.is_empty() {
            crate::producao::cobre(tx, id, valor, &feitos).await?;
        }
    }
    a_da_visita(tx, fuso, compromisso).await?.ok_or_else(nada)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_conta_e_a_do_banco_central() {
        // Valor de conferência do CRC-16/CCITT-FALSE, e o exemplo do manual do BR Code.
        assert_eq!(conta("123456789"), 0x29B1);
        let manual = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d1-a456-4266554400005204000053039865802BR5913Fulano de Tal6008BRASILIA62070503***6304";
        assert_eq!(format!("{:04X}", conta(manual)), "1D3D");
    }

    #[test]
    fn o_codigo_leva_valor_e_dono() {
        let r = Recebe {
            tipo: "email".into(),
            chave: "caixa@lumiar.exemplo".into(),
            nome: simples("Clínica São João & Cia, atenção", 25),
            cidade: simples("São Paulo", 15),
            versao: 1,
        };
        assert_eq!(r.nome, "Clinica Sao Joao Cia aten");
        let id = Uuid::from_u128(u128::MAX);
        let c = codigo(&r, 40_005, id);
        assert!(
            c.contains("5406400.05") && c.contains("6009Sao Paulo") && c.contains("0120caixa@lumiar.exemplo"),
            "{c}"
        );
        assert_eq!(marca(id).len(), 25);
        assert_eq!(
            u128::from_str_radix(&marca(id), 36).unwrap(),
            id.as_u128(),
            "do extrato volta ao lançamento"
        );
        assert_eq!(format!("{:04X}", conta(&c[..c.len() - 4])), c[c.len() - 4..]);
    }

    #[test]
    fn a_chave_entra_como_a_pessoa_cola() {
        assert_eq!(chave("cnpj", "11.222.333/0001-81").unwrap(), "11222333000181");
        assert_eq!(chave("telefone", "+55 (11) 90000-0000").unwrap(), "+5511900000000");
        assert_eq!(chave("telefone", "(55) 90000-0000").unwrap(), "+5555900000000", "DDD 55 não é o país");
        assert_eq!(chave("email", " Caixa@Lumiar.exemplo ").unwrap(), "caixa@lumiar.exemplo");
        for (t, c) in [
            ("cpf", "111.111.111-11"),
            ("telefone", "90000"),
            ("email", "a@b@c.d"),
            ("aleatoria", "x"),
            ("outra", "x"),
        ] {
            assert!(chave(t, c).is_err(), "{t} {c}");
        }
    }
}
