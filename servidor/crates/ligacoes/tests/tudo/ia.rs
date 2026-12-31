//! A IA ligada por MCP, do jeito que um programa de verdade pede, e a fila que uma pessoa decide.

use apoio::{PIN, igual};
use axum::http::{HeaderMap, StatusCode};
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{Mesa, TUDO};

pub const HOJE: &str = "2026-07-28";

impl Mesa {
    pub async fn ia(&self, n: usize, modo: &str, alcance: &[&str]) -> String {
        let corpo =
            json!({ "nome": "Claude da recepção", "alcance": alcance, "modo": modo, "dias": 90, "pin": PIN });
        let (st, v) = self.b.pede(n, Cargo::Gerencia, "POST", "/ligacoes/ia", Some(corpo)).await;
        assert_eq!(st, StatusCode::CREATED, "{v}");
        v["chave"].as_str().unwrap().to_owned()
    }

    /// Como um programa de hoje: versão, método e nome no cabeçalho e no corpo.
    pub async fn rpc(
        &self,
        slug: &str,
        quem: &str,
        metodo: &str,
        mut params: Value,
    ) -> (StatusCode, HeaderMap, Value) {
        params["_meta"] = json!({ "io.modelcontextprotocol/protocolVersion": HOJE, "io.modelcontextprotocol/clientCapabilities": {} });
        let nome = params["name"].as_str().unwrap_or_default().to_owned();
        let corpo = json!({ "jsonrpc": "2.0", "id": 1, "method": metodo, "params": params });
        let mais = [("mcp-protocol-version", HOJE), ("mcp-method", metodo), ("mcp-name", nome.as_str())];
        self.fora(slug, quem, "POST", "/mcp", corpo, &mais).await
    }

    /// Chama uma ferramenta e devolve o que ela respondeu.
    pub async fn usa(&self, quem: &str, nome: &str, arg: Value) -> Value {
        let (st, _, v) =
            self.rpc("lumiar", quem, "tools/call", json!({ "name": nome, "arguments": arg })).await;
        assert_eq!(st, StatusCode::OK, "{nome}: {v}");
        v["result"].clone()
    }
    pub async fn certo(&self, quem: &str, nome: &str, arg: Value) -> Value {
        let r = self.usa(quem, nome, arg).await;
        assert_eq!(r["isError"], false, "{nome}: {r}");
        assert_eq!(r["content"][0]["text"], r["structuredContent"].to_string());
        r["structuredContent"].clone()
    }

    async fn fila(&self) -> Vec<Value> {
        self.gerencia("GET", "/ligacoes/ia/pedidos", Value::Null).await["itens"].as_array().unwrap().clone()
    }
    async fn aprova(&self, c: Cargo, p: &Value, corpo: Value) -> (StatusCode, Value) {
        let rota = format!("/ligacoes/ia/pedidos/{}/aprovar", p["id"].as_str().unwrap());
        let mut sim = json!({ "versao": p["versao"], "visto": p["visto"] });
        if !corpo.is_null() {
            sim["corpo"] = corpo;
        }
        self.b.pede(0, c, "POST", &rota, Some(sim)).await
    }

    fn quem_vem(&self, dias: i64, h: i64) -> Value {
        json!({ "paciente": { "nome": "Otto Lemos", "telefone": "(11) 98888-0002" }, "tipo_id": self.tipo,
            "profissional_id": self.b.casas[0].profissional, "comeca_em": self.as_(dias, h) })
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn um_programa_de_hoje_se_apresenta_e_le(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.ia(0, "le", &["agenda.ler", "pacientes.ler"]).await;
    let (st, h, v) = m.rpc("lumiar", &k, "server/discover", json!({})).await;
    assert_eq!((st, h["cache-control"].to_str().unwrap()), (StatusCode::OK, "no-store"), "{v}");
    let r = &v["result"];
    assert_eq!(
        (&r["supportedVersions"][0], &r["resultType"], &r["cacheScope"]),
        (&json!(HOJE), &json!("complete"), &json!("private"))
    );
    assert!(r["instructions"].as_str().unwrap().contains("Você só lê"));
    assert!(r["_meta"]["io.modelcontextprotocol/serverInfo"]["name"] == "silvea" && r["ttlMs"].is_i64());

    let (_, _, v) = m.rpc("lumiar", &k, "tools/list", json!({})).await;
    let l = v["result"]["tools"].as_array().unwrap();
    assert!(
        l.iter().all(|f| f["annotations"]["readOnlyHint"] == true),
        "chave que só lê não vê ferramenta que muda"
    );
    assert!(l.iter().all(|f| f["inputSchema"]["type"] == "object" && f["outputSchema"]["type"] == "object"));
    assert!(!l.iter().any(|f| f["name"] == "ver_recebimentos"), "fora do alcance não aparece");

    let c = m.marca(1, 9).await;
    let dia = m.as_(1, 9)[..10].to_owned();
    let a = m.certo(&k, "ver_agenda", json!({ "de": dia, "ate": dia, "profissional_id": null })).await;
    assert_eq!(a["itens"][0]["id"], c["id"]);
    // Nove da manhã na clínica é nove na resposta, e não meio-dia de outro fuso.
    assert_eq!(a["itens"][0]["comeca_em"], m.as_(1, 9));
    assert!(a["itens"][0]["paciente"]["nome"].is_string());
    assert!(!a.to_string().contains("segredo-da-nota"), "observação não sai");
    let onde = m.certo(&k, "ver_clinica", json!({})).await;
    assert!(onde["agora"].as_str().unwrap().ends_with("-03:00"), "{onde}");

    let (_, _, v) = m.rpc("lumiar", &k, "prompts/list", json!({})).await;
    let nomes: Vec<_> =
        v["result"]["prompts"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(
        nomes,
        ["quem_falta_confirmar", "encaixar_buracos"],
        "fechar o dia usa dinheiro, e esta chave não vê"
    );
    let (_, _, v) = m
        .rpc(
            "lumiar",
            &k,
            "prompts/get",
            json!({ "name": "quem_falta_confirmar", "arguments": { "dia": dia } }),
        )
        .await;
    assert!(v["result"]["messages"][0]["content"]["text"].as_str().unwrap().contains(&dia));

    // Erro da clínica volta como resposta, para a IA tentar de outro jeito.
    let r = m.usa(&k, "ver_agenda", json!({ "de": "amanhã", "ate": dia })).await;
    assert_eq!(r["isError"], true);
    assert!(r["content"][0]["text"].as_str().unwrap().contains("O campo de precisa ser um dia"), "{r}");
    // Cada chamada tem a linha dela, sem dado de ninguém.
    let v = m.gerencia("GET", "/ligacoes/registro?ligacao=ia", Value::Null).await;
    let l = v["itens"].as_array().unwrap();
    assert_eq!(l.len(), 3, "{v}");
    assert_eq!((&l[0]["o_que"], &l[0]["situacao"]), (&json!("Leitura da agenda"), &json!("errada")));
    assert!(
        l.iter().all(|x| x["ms"].is_i64())
            && !["90000-0001", "900000001"].iter().any(|x| v.to_string().contains(x))
    );
    let ias = m.gerencia("GET", "/ligacoes/ia", Value::Null).await;
    let rota = format!("/ligacoes/registro?chave={}", ias["itens"][0]["id"].as_str().unwrap());
    assert_eq!(m.gerencia("GET", &rota, Value::Null).await["itens"].as_array().unwrap().len(), 3);
    assert_eq!(ias["endereco"], "http://lumiar.localhost:8081/mcp");
    assert_eq!(
        m.gerencia("GET", "/ligacoes/chaves", Value::Null).await["itens"],
        json!([]),
        "a da IA fica na lista dela"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn um_programa_de_antes_ainda_fala(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.ia(0, "pede", &["agenda.ler", "agenda.marcar"]).await;
    let manda = async |metodo: &str, params: Value, mais: &[(&str, &str)]| {
        m.fora(
            "lumiar",
            &k,
            "POST",
            "/mcp",
            json!({ "jsonrpc": "2.0", "id": "a", "method": metodo, "params": params }),
            mais,
        )
        .await
    };
    for (pede, vem) in [("2025-06-18", "2025-06-18"), ("2024-11-05", "2025-11-25")] {
        let (st, h, v) = manda("initialize", json!({ "protocolVersion": pede, "capabilities": {}, "clientInfo": { "name": "x", "version": "1" } }), &[]).await;
        assert_eq!(
            (st, &v["result"]["protocolVersion"], &v["id"]),
            (StatusCode::OK, &json!(vem), &json!("a")),
            "{v}"
        );
        assert!(h.get("mcp-session-id").is_none() && v["result"].get("resultType").is_none());
    }
    let com = [("mcp-protocol-version", "2025-06-18")];
    let (st, _, _) = m
        .fora(
            "lumiar",
            &k,
            "POST",
            "/mcp",
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            &com,
        )
        .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    assert_eq!(manda("ping", json!({}), &com).await.2["result"], json!({}));
    let v = manda("tools/list", json!({}), &com).await.2;
    assert!(v["result"]["tools"].as_array().unwrap().iter().any(|f| f["name"] == "marcar_horario"));
    let v = manda("tools/call", json!({ "name": "ver_tipos_de_atendimento" }), &com).await.2;
    assert_eq!(v["result"]["structuredContent"]["itens"][0]["nome"], "Consulta", "{v}");
    assert_eq!(
        manda("tools/list", json!({}), &[("mcp-protocol-version", "2024-11-05")]).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(manda("resources/list", json!({}), &com).await.2["error"]["code"], -32601);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_protocolo_recusa_o_que_nao_bate(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.ia(0, "le", &["agenda.ler"]).await;
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": HOJE, "io.modelcontextprotocol/clientCapabilities": {} });
    let corpo = |metodo: &str, params: Value| json!({ "jsonrpc": "2.0", "id": 7, "method": metodo, "params": params });
    let chama = |nome: &str| corpo("tools/call", json!({ "name": nome, "arguments": {}, "_meta": meta }));
    let v = ("mcp-protocol-version", HOJE);
    let velha = json!({ "io.modelcontextprotocol/protocolVersion": "2030-01-01", "io.modelcontextprotocol/clientCapabilities": {} });
    let sem = json!({ "io.modelcontextprotocol/protocolVersion": HOJE });
    type Caso<'a> = (Value, Vec<(&'a str, &'a str)>, u16, i64);
    let casos: Vec<Caso<'_>> = vec![
        (
            chama("ver_clinica"),
            vec![v, ("mcp-method", "tools/list"), ("mcp-name", "ver_clinica")],
            400,
            -32020,
        ),
        (
            chama("ver_clinica"),
            vec![v, ("mcp-method", "tools/call"), ("mcp-name", "ver_agenda")],
            400,
            -32020,
        ),
        (chama("ver_clinica"), vec![v, ("mcp-method", "tools/call")], 400, -32020),
        (chama("ver_clinica"), vec![("mcp-method", "tools/call"), ("mcp-name", "ver_clinica")], 400, -32020),
        (
            corpo("tools/list", json!({ "_meta": velha })),
            vec![("mcp-protocol-version", "2030-01-01")],
            400,
            -32022,
        ),
        (corpo("tools/list", json!({ "_meta": sem })), vec![v, ("mcp-method", "tools/list")], 400, -32602),
        (corpo("tools/list", json!({})), vec![v, ("mcp-method", "tools/list")], 400, -32602),
        (corpo("nada/disso", json!({ "_meta": meta })), vec![v, ("mcp-method", "nada/disso")], 404, -32601),
        (json!([chama("ver_clinica")]), vec![v], 400, -32600),
        (json!({ "id": 1, "method": "ping" }), vec![], 400, -32600),
        (
            chama("apagar_tudo"),
            vec![v, ("mcp-method", "tools/call"), ("mcp-name", "apagar_tudo")],
            400,
            -32602,
        ),
    ];
    for (c, mais, http, codigo) in casos {
        let (st, _, r) = m.fora("lumiar", &k, "POST", "/mcp", c.clone(), &mais).await;
        assert_eq!((st.as_u16(), r["error"]["code"].as_i64()), (http, Some(codigo)), "{c} {mais:?}: {r}");
    }
    let mais = [v, ("mcp-method", "tools/call"), ("mcp-name", "=?base64?dmVyX2NsaW5pY2E=?=")];
    assert_eq!(m.fora("lumiar", &k, "POST", "/mcp", chama("ver_clinica"), &mais).await.0, StatusCode::OK);
    let (st, _, r) =
        m.cru("lumiar", "POST", "/mcp", b"{".to_vec(), &[("authorization", &format!("Bearer {k}"))]).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8(r).unwrap().contains("-32700"));
    for metodo in ["GET", "DELETE"] {
        assert_eq!(
            m.fora("lumiar", &k, metodo, "/mcp", Value::Null, &[]).await.0,
            StatusCode::METHOD_NOT_ALLOWED
        );
    }
    // Página de outro site, aberta no navegador de alguém.
    let fora = [("origin", "https://golpe.example")];
    assert_eq!(
        m.fora("lumiar", &k, "POST", "/mcp", corpo("ping", json!({})), &fora).await.0,
        StatusCode::FORBIDDEN
    );
    let daqui = [("origin", "http://lumiar.localhost:8081")];
    assert_eq!(
        m.fora("lumiar", &k, "POST", "/mcp", corpo("ping", json!({})), &daqui).await.0,
        StatusCode::OK
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chave_de_um_lado_nao_abre_o_outro(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let (ia, sistema) = (m.ia(0, "pede", &TUDO).await, m.chave(0, &TUDO).await);
    let (st, _, v) = m.fora("lumiar", &ia, "GET", "/aberta", Value::Null, &[]).await;
    assert_eq!(
        (st, &v["erro"]["codigo"]),
        (StatusCode::FORBIDDEN, &json!("chave_de_ia")),
        "pela API ela escaparia da fila"
    );
    let (st, _, v) = m.rpc("lumiar", &sistema, "tools/list", json!({})).await;
    assert_eq!((st, &v["erro"]["codigo"]), (StatusCode::FORBIDDEN, &json!("chave_de_sistema")));
    // O vizinho, a chave inventada e nenhuma: a mesma resposta, que diz onde entrar.
    for (slug, k) in [("aroeira", ia.as_str()), ("lumiar", "slc_0"), ("lumiar", "")] {
        let (st, h, _) = m.rpc(slug, k, "tools/list", json!({})).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
        let d = h["www-authenticate"].to_str().unwrap();
        assert!(
            d.contains(&format!(
                "resource_metadata=\"http://{slug}.localhost:8081/.well-known/oauth-protected-resource/mcp\""
            )),
            "{d}"
        );
    }
    // Cortada, para no pedido seguinte, e o que ela pediu sai da fila.
    m.certo(&ia, "marcar_horario", m.quem_vem(1, 10)).await;
    assert_eq!(m.fila().await.len(), 1);
    let id =
        m.gerencia("GET", "/ligacoes/ia", Value::Null).await["itens"][0]["id"].as_str().unwrap().to_owned();
    m.gerencia("DELETE", &format!("/ligacoes/chaves/{id}"), json!({ "motivo": "Trocamos de programa" }))
        .await;
    assert_eq!(m.rpc("lumiar", &ia, "tools/list", json!({})).await.0, StatusCode::UNAUTHORIZED);
    assert!(m.fila().await.is_empty());
    // Módulo desligado: o endereço não existe.
    let ia = m.ia(0, "le", &TUDO).await;
    m.modulo("ia_ligada", "desligado").await;
    assert_eq!(m.rpc("lumiar", &ia, "tools/list", json!({})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        m.cru("lumiar", "GET", "/.well-known/oauth-authorization-server", vec![], &[]).await.0,
        StatusCode::NOT_FOUND
    );
    m.modulo("ia_ligada", "ligado").await;
    m.modulo("api", "desligado").await;
    assert_eq!(
        m.rpc("lumiar", &ia, "tools/list", json!({})).await.0,
        StatusCode::NOT_FOUND,
        "depende das Ligações"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_ela_pede_espera_gente_e_volta_inteiro(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.ia(0, "pede", &TUDO).await;
    let zero = m.b.foto(0).await;
    let mut arg = m.quem_vem(1, 10);
    arg["por_que"] = "Ele ligou pedindo a manhã.".into();
    let p = m.certo(&k, "marcar_horario", arg.clone()).await;
    assert_eq!((&p["pedido"], &p["situacao"]), (&json!(1), &json!("espera")));
    igual(&m.b.foto(0).await, &zero, "o ensaio não deixa rastro");
    assert_eq!(m.num("select count(*) from passos where acao like '%pela_ligacao'").await, 0);
    // Repetir devolve o mesmo pedido, mesmo com outra explicação.
    arg["por_que"] = "De novo".into();
    assert_eq!(m.certo(&k, "marcar_horario", arg).await["pedido"], 1);
    // O que não daria certo nem chega a gente.
    let r = m.usa(&k, "marcar_horario", m.quem_vem(1, 3)).await;
    assert_eq!(r["isError"], true);
    assert!(r["content"][0]["text"].as_str().unwrap().contains("não está mais livre"));

    let f = m.fila().await;
    assert_eq!(f.len(), 1);
    let x = &f[0];
    assert_eq!(
        (&x["quem"], &x["tipo"], &x["por_que"]),
        (&json!("Otto Lemos"), &json!("Consulta"), &json!("Ele ligou pedindo a manhã."))
    );
    assert!(x["pode"] == true && x["ia"]["nome"] == "Claude da recepção");
    assert_eq!(x["mudancas"][0], json!({ "campo": "telefone", "antes": null, "depois": "(11) 98888-0002" }));

    // Ajusta a hora e aprova. Roda pela mesma regra, no passo de quem aprovou.
    let (st, v) = m.aprova(Cargo::Recepcao, x, json!({ "comeca_em": m.as_(1, 11) })).await;
    assert_eq!(
        (st, &v["situacao"], &v["ajustado"]),
        (StatusCode::OK, &json!("aprovado"), &json!(true)),
        "{v}"
    );
    let quem: String = sqlx::query_scalar("select u.cargo from passos p join usuarios u on u.id = p.usuario_id where p.acao = 'marcou_pela_ligacao'")
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    assert_eq!(quem, "Recepcao");
    let v = m.certo(&k, "ver_pedidos", json!({ "pedido": 1 })).await;
    let i = &v["itens"][0];
    assert_eq!((&i["situacao"], &i["ajustado"]), (&json!("aprovado"), &json!(true)));
    let dia = m.as_(1, 11)[..10].to_owned();
    let a = m.certo(&k, "ver_agenda", json!({ "de": dia, "ate": dia })).await;
    assert_eq!((&a["itens"][0]["id"], &a["itens"][0]["comeca_em"]), (&i["id"], &json!(m.as_(1, 11))));
    // Decidido uma vez só.
    let (st, v) = m.aprova(Cargo::Gerencia, x, Value::Null).await;
    assert_eq!((st, &v["erro"]["codigo"]), (StatusCode::CONFLICT, &json!("ja_decidido")));
    // Volta como qualquer ação, com a ficha que nasceu junto, e a IA fica sabendo.
    m.desfaz().await;
    igual(&m.b.foto(0).await, &zero, "desfeito");
    assert_eq!(m.certo(&k, "ver_pedidos", json!({})).await["itens"][0]["situacao"], "desfeito");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_pedido_mostra_o_antes_e_o_depois(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.ia(0, "pede", &TUDO).await;
    let c = m.marca(2, 9).await;
    let paciente = m.b.casas[0].paciente;
    m.certo(&k, "confirmar_horario", json!({ "id": c["id"] })).await;
    m.certo(&k, "desmarcar_horario", json!({ "id": c["id"], "motivo": "Viajou" })).await;
    let ficha = m.certo(&k, "ver_paciente", json!({ "id": paciente })).await;
    m.certo(&k, "corrigir_cadastro", json!({ "id": paciente, "versao": ficha["versao"], "telefone": "(11) 97777-0003", "nome": ficha["nome"] })).await;
    m.certo(&k, "anotar_contato", json!({ "nome": "Vera Sá", "telefone": "11966660004", "origem": "Site" }))
        .await;
    let f = m.fila().await;
    let um = |nome: &str| f.iter().find(|p| p["ferramenta"] == nome).unwrap();
    assert_eq!(
        um("confirmar_horario")["mudancas"],
        json!([{ "campo": "situacao", "antes": "marcado", "depois": "confirmado" }])
    );
    assert_eq!(um("desmarcar_horario")["mudancas"][1]["depois"], "Viajou");
    assert_eq!(
        um("corrigir_cadastro")["mudancas"],
        json!([{ "campo": "telefone", "antes": "(11) 90000-0001", "depois": "(11) 97777-0003" }]),
        "o que veio igual não é mudança"
    );
    assert_eq!(
        (&um("anotar_contato")["tem_volta"], &um("anotar_contato")["quem"]),
        (&json!(false), &json!("Vera Sá"))
    );

    // O horário andou depois que a pessoa abriu a fila: ela confere de novo, com o que há agora.
    m.anda(&c, "confirmado").await;
    let (st, v) = m.aprova(Cargo::Gerencia, um("desmarcar_horario"), Value::Null).await;
    assert_eq!((st, &v["erro"]["codigo"]), (StatusCode::CONFLICT, &json!("versao_antiga")));
    let f2 = m.fila().await;
    let de_novo = f2.iter().find(|p| p["ferramenta"] == "desmarcar_horario").unwrap();
    assert_eq!(de_novo["mudancas"][0]["antes"], "confirmado");
    assert_eq!(m.aprova(Cargo::Gerencia, de_novo, Value::Null).await.0, StatusCode::OK);
    // A ficha andou desde que a IA leu, e quem aprova já viu a de agora: vale.
    m.faz("update pacientes set versao = versao + 1, email = 'novo@exemplo.com' where telefone = '(11) 90000-0001'").await;
    let f = m.fila().await;
    let ficha = f.iter().find(|p| p["ferramenta"] == "corrigir_cadastro").unwrap();
    assert_eq!(m.aprova(Cargo::Gerencia, ficha, Value::Null).await.0, StatusCode::OK);
    assert_eq!(
        m.num(
            "select count(*) from pacientes where telefone = '(11) 97777-0003' and email = 'novo@exemplo.com'"
        )
        .await,
        1
    );
    // Pedir o que já está assim não ocupa a fila de ninguém.
    let espera = m.num("select count(*) from ligacoes_ia_pedidos").await;
    let igual = m.usa(&k, "desmarcar_horario", json!({ "id": c["id"], "motivo": "Viajou" })).await;
    assert!(igual.to_string().contains("Já está assim na clínica"), "{igual}");
    assert_eq!(m.num("select count(*) from ligacoes_ia_pedidos").await, espera);
    // Recusar leva o recado, e nada muda.
    let c = f.iter().find(|p| p["ferramenta"] == "anotar_contato").unwrap();
    let rota = format!("/ligacoes/ia/pedidos/{}/recusar", c["id"].as_str().unwrap());
    m.gerencia("POST", &rota, json!({ "versao": c["versao"], "recado": "Já falamos com ela." })).await;
    let v = m.certo(&k, "ver_pedidos", json!({ "pedido": c["numero"] })).await;
    assert_eq!(
        (&v["itens"][0]["situacao"], &v["itens"][0]["recado"]),
        (&json!("recusado"), &json!("Já falamos com ela."))
    );
    assert_eq!(m.num("select count(*) from contatos").await, 0);
    let d = m.gerencia("GET", "/ligacoes/ia/pedidos?situacao=decididos", Value::Null).await;
    assert_eq!(d["itens"].as_array().unwrap().len(), 3, "{d}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_decide_quem_poderia_fazer(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.ia(0, "pede", &TUDO).await;
    m.certo(&k, "marcar_horario", m.quem_vem(1, 10)).await;
    let x = m.fila().await.remove(0);
    let rota = format!("/ligacoes/ia/pedidos/{}/aprovar", x["id"].as_str().unwrap());
    let sim = json!({ "versao": x["versao"], "visto": x["visto"] });
    // Quem não mexe na agenda não vê nem decide.
    let (st, _) = m.b.pede(0, Cargo::Financeiro, "GET", "/ligacoes/ia/pedidos", None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = m.b.pede(0, Cargo::Financeiro, "POST", &rota, Some(sim.clone())).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    // O vizinho não acha.
    let (st, v) = m.b.pede(1, Cargo::Gerencia, "GET", "/ligacoes/ia/pedidos", None).await;
    assert_eq!((st, &v["itens"]), (StatusCode::OK, &json!([])));
    for vai in ["aprovar", "recusar"] {
        let corpo = if vai == "aprovar" { sim.clone() } else { json!({ "versao": 1 }) };
        let r = rota.replace("aprovar", vai);
        assert_eq!(
            m.b.pede(1, Cargo::Gerencia, "POST", &r, Some(corpo)).await.0,
            StatusCode::NOT_FOUND,
            "{vai}"
        );
    }
    // Ligar uma IA é da gerência, com PIN.
    let nova = json!({ "nome": "x1", "alcance": ["agenda.ler"], "modo": "pede", "dias": 30, "pin": PIN });
    assert_eq!(
        m.b.pede(0, Cargo::Recepcao, "POST", "/ligacoes/ia", Some(nova.clone())).await.0,
        StatusCode::FORBIDDEN
    );
    for (campo, ruim, codigo) in [
        ("pin", json!("0000"), "pin_errado"),
        ("modo", json!("manda"), "modo_invalido"),
        ("dias", json!(400), "dias_invalidos"),
        ("alcance", json!(["prontuario.ler"]), "alcance_invalido"),
    ] {
        let mut n = nova.clone();
        n[campo] = ruim;
        let (st, v) = m.b.pede(0, Cargo::Gerencia, "POST", "/ligacoes/ia", Some(n)).await;
        assert_eq!((st, &v["erro"]["codigo"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!(codigo)));
    }
    // Vencido não se aprova, e sai da fila sozinho.
    m.faz("update ligacoes_ia_pedidos set expira_em = now()").await;
    let (st, v) = m.aprova(Cargo::Gerencia, &x, Value::Null).await;
    assert_eq!((st, &v["erro"]["codigo"]), (StatusCode::CONFLICT, &json!("pedido_vencido")));
    assert!(m.fila().await.is_empty());
    assert_eq!(m.certo(&k, "ver_pedidos", json!({})).await["itens"][0]["situacao"], "vencido");
    // Venceu: o mesmo pedido agora é outro.
    assert_eq!(m.certo(&k, "marcar_horario", m.quem_vem(1, 10)).await["pedido"], 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sozinha_ela_faz_so_o_que_tem_volta(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.ia(0, "faz", &TUDO).await;
    let zero = m.b.foto(0).await;
    let v = m.certo(&k, "marcar_horario", m.quem_vem(1, 10)).await;
    assert_eq!((&v["situacao"], &v["comeca_em"]), (&json!("marcado"), &json!(m.as_(1, 10))), "{v}");
    assert_eq!(m.certo(&k, "confirmar_horario", json!({ "id": v["id"] })).await["situacao"], "confirmado");
    // Do último para o primeiro, cada um pelo passo dele.
    let l: Vec<uuid::Uuid> =
        sqlx::query_scalar("select id from passos where acao like '%pela_ligacao' order by id desc")
            .fetch_all(&m.b.dono)
            .await
            .unwrap();
    assert_eq!(l.len(), 2);
    for passo in l {
        assert_eq!(m.b.volta(0, Cargo::Gerencia, passo, "desfazer").await.0, StatusCode::OK);
    }
    igual(&m.b.foto(0).await, &zero, "desfeito");
    // Contato novo não tem volta no histórico: vira pedido mesmo assim.
    let v = m
        .certo(
            &k,
            "anotar_contato",
            json!({ "nome": "Vera Sá", "telefone": "11966660004", "origem": "Site" }),
        )
        .await;
    assert_eq!((&v["pedido"], &v["situacao"]), (&json!(1), &json!("espera")));
    assert_eq!(m.num("select count(*) from contatos").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_fila_tem_fim_e_os_numeros_nao_se_repetem(dono: PgPool) {
    let m = std::sync::Arc::new(Mesa::nova(dono).await);
    let k = m.ia(0, "pede", &["contatos.gravar", "agenda.ler"]).await;
    let mut l = vec![];
    for i in 0..34 {
        let (m, k) = (m.clone(), k.clone());
        l.push(tokio::spawn(async move {
            m.usa(
                &k,
                "anotar_contato",
                json!({ "nome": format!("Contato {i}"), "telefone": "11966660004", "origem": "Site" }),
            )
            .await
        }));
    }
    let mut numeros = vec![];
    let mut cheia = 0;
    for x in l {
        let r = x.await.unwrap();
        match r["structuredContent"]["pedido"].as_i64() {
            Some(n) => numeros.push(n),
            None => cheia += 1,
        }
    }
    numeros.sort_unstable();
    assert_eq!((numeros, cheia), ((1..=30).collect::<Vec<_>>(), 4));
}
