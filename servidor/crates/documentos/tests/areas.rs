//! O que muda por profissão: as folhas, o papel do animal e as perguntas antes de chegar.
#![allow(clippy::unwrap_used)]
mod comum;

use axum::http::StatusCode;
use comum::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn conselho(b: &Prova, sigla: &str) {
    sqlx::query("update profissionais set conselho = $1 where clinica_id = $2")
        .bind(sigla)
        .bind(b.casas[0].id)
        .execute(&b.dono)
        .await
        .unwrap();
}

async fn nomes(b: &Prova, cargo: nucleo::Cargo, rota: &str) -> (Value, Vec<String>) {
    let (st, l) = b.pede(0, cargo, "GET", rota, None).await;
    assert_eq!(st, StatusCode::OK, "{l}");
    let nomes =
        l["itens"].as_array().unwrap().iter().map(|m| m["nome"].as_str().unwrap().to_owned()).collect();
    (l["areas"].clone(), nomes)
}

/// O id da folha pronta, pelo nome, na área pedida.
async fn folha(b: &Prova, area: &str, nome: &str) -> String {
    let (_, l) = b.pede(0, Gerencia, "GET", &format!("/documentos/modelos?area={area}"), None).await;
    let l = l["itens"].as_array().unwrap().clone();
    l.iter().find(|m| m["nome"] == nome).unwrap()["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_ve_as_folhas_da_sua_area(dono: PgPool) {
    let b = banca(dono).await;
    let (areas, medicas) = nomes(&b, Profissional, "/documentos/modelos").await;
    assert_eq!((areas, medicas.len()), (json!(["medica"]), 5), "a médica não nota diferença");

    areas_da(&b, 0, &["nutricao", "psicologia"]).await;
    conselho(&b, "CRP 12345 SP").await;
    let (areas, dela) = nomes(&b, Profissional, "/documentos/modelos").await;
    assert_eq!(areas, json!(["psicologia"]));
    assert!(dela.contains(&"Laudo Psicológico".into()) && !dela.contains(&"Relatório nutricional".into()));
    assert!(!dela.contains(&"Atestado".into()), "psicologia tem o próprio atestado");
    let (areas, casa) = nomes(&b, Recepcao, "/documentos/modelos").await;
    assert_eq!(areas, json!(["nutricao", "psicologia"]));
    assert!(casa.contains(&"Laudo Psicológico".into()) && casa.contains(&"Relatório nutricional".into()));
    let (_, bichos) = nomes(&b, Profissional, "/documentos/modelos?area=veterinaria").await;
    assert!(
        bichos.contains(&"Termo de eutanásia".into())
            && !bichos.contains(&"Declaração de comparecimento".into())
    );
    // Conselho que a clínica não tem não esconde nada dela.
    conselho(&b, "CRM 1 SP").await;
    assert_eq!(nomes(&b, Profissional, "/documentos/modelos").await.0, json!(["nutricao", "psicologia"]));
    let r = b.pede(0, Profissional, "GET", "/documentos/modelos?area=astrologia", None).await;
    assert_eq!(codigo(&r), (422, "area_desconhecida"));

    let (_, l) = b.pede(0, Gerencia, "GET", "/documentos/modelos?area=psicologia", None).await;
    let laudo =
        l["itens"].as_array().unwrap().iter().find(|m| m["nome"] == "Laudo Psicológico").unwrap().clone();
    assert_eq!(
        (&laudo["normas"][0]["nome"], &laudo["conferir"]),
        (&json!("Resolução CFP 6/2019"), &json!(false))
    );
    // O ajuste por frase não tira o que a norma pede: o texto de fábrica continua à mão depois que a clínica muda o dela.
    let pedido = laudo["da_norma"].as_str().unwrap().to_owned();
    assert!(pedido.contains("[conclusão]") && pedido.contains("sigiloso"));
    let novo = json!({ "versao": 0, "tipo": "outro", "nome": "Laudo", "texto": "Só isto.", "assina": "profissional" });
    let rota = format!("/documentos/modelos/{}", laudo["id"].as_str().unwrap());
    let (_, v) = b.pede(0, Gerencia, "PUT", &rota, Some(novo)).await;
    assert_eq!((&v["texto"], &v["da_norma"]), (&json!("Só isto."), &json!(pedido)));
    let (_, l) = b.pede(0, Gerencia, "GET", "/documentos/modelos?area=nutricao", None).await;
    let sem = l["itens"].as_array().unwrap().iter().find(|m| m["nome"] == "Orientação nutricional").unwrap();
    assert_eq!(sem["da_norma"], json!(""));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_norma_e_do_conselho_de_quem_usa_a_folha(dono: PgPool) {
    let b = banca(dono).await;
    let cita = async |area: &str, nome: &str| {
        let rota = format!("/documentos/modelos?area={area}");
        let (_, l) = b.pede(0, Gerencia, "GET", &rota, None).await;
        let m = l["itens"].as_array().unwrap().iter().find(|m| m["nome"] == nome).unwrap().clone();
        let nomes: Vec<String> =
            m["normas"].as_array().unwrap().iter().map(|n| n["nome"].as_str().unwrap().into()).collect();
        (nomes.join(", "), m["conferir"] == true, m["da_norma"] != "")
    };
    let c = "Resolução COFFITO";
    for (area, normas) in [
        ("fisioterapia", format!("{c} 414/2012, {c} 464/2016")),
        ("terapia_ocupacional", format!("{c} 415/2012")),
        ("fono", "Resolução CFFa 645/2021".to_owned()),
    ] {
        assert_eq!(cita(area, "Relatório de evolução").await, (normas, false, true), "{area}");
    }
    // Sem norma do conselho dela, a folha é texto da casa, a conferir.
    assert_eq!(cita("fono", "Plano de tratamento").await, (String::new(), true, false));
    assert_eq!(cita("estetica", "Autorização de uso de imagem").await.0, "Código Civil, artigo 20");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn papel_de_quem_atende_pede_registro_onde_ha_conselho(dono: PgPool) {
    let b = banca(dono).await;
    let sai = async |area: &str, nome: &str, campos: Value| {
        areas_da(&b, 0, &[area]).await;
        let (st, d) = b.doc(Profissional, &folha(&b, area, nome).await, campos).await;
        assert_eq!(st, StatusCode::CREATED, "{d}");
        b.emite(Profissional, &d, json!({})).await
    };
    sqlx::query("update profissionais set conselho = null").execute(&b.dono).await.unwrap();
    let em = json!({ "especialidade": "cardiologia", "resumo": "Sopro." });
    assert_eq!(codigo(&sai("medica", "Encaminhamento", em.clone()).await), (409, "sem_conselho"));
    let pe = json!({ "cuidados": "Secar bem.", "outros sinais": "dor" });
    let r = sai("podologia", "Cuidados com os pés em casa", pe).await;
    assert_eq!(r.0, StatusCode::OK, "podologia não tem conselho próprio: {}", r.1);
    conselho(&b, "CRM 1 SP").await;
    assert_eq!(sai("medica", "Encaminhamento", em).await.0, StatusCode::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_folha_de_uma_profissao_so_sai_dela(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, 0, &["medica", "psicologia"]).await;
    let (laudo, atestado) =
        (folha(&b, "psicologia", "Laudo Psicológico").await, folha(&b, "medica", "Atestado").await);
    for (sigla, dela, da_outra) in [("CRM 1 SP", &atestado, &laudo), ("CRP 12345 SP", &laudo, &atestado)] {
        conselho(&b, sigla).await;
        let r = b.doc(Profissional, da_outra, json!({})).await;
        assert_eq!(codigo(&r), (422, "outra_area"), "{sigla}: {}", r.1);
        assert_eq!(b.doc(Profissional, dela, json!({})).await.0, StatusCode::CREATED, "{sigla}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn modelo_da_clinica_guarda_a_area(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, 0, &["nutricao", "podologia"]).await;
    let id = folha(&b, "nutricao", "Orientação nutricional").await;
    let rota = format!("/documentos/modelos/{id}");
    let m = json!({ "versao": 0, "tipo": "outro", "nome": "Orientação da casa", "texto": "Beba água, [nome do paciente].", "assina": "profissional" });
    let (st, v) = b.pede(0, Gerencia, "PUT", &rota, Some(m.clone())).await;
    assert_eq!(
        (st, &v["areas"], &v["conferir"]),
        (StatusCode::OK, &json!(["nutricao"]), &json!(false)),
        "{v}"
    );
    let mut outra = m.clone();
    outra["versao"] = 1.into();
    outra["areas"] = json!(["podologia", "podologia"]);
    let (_, v) = b.pede(0, Gerencia, "PUT", &rota, Some(outra.clone())).await;
    assert_eq!(v["areas"], json!(["podologia"]), "{v}");
    assert!(
        !nomes(&b, Gerencia, "/documentos/modelos?area=nutricao")
            .await
            .1
            .contains(&"Orientação da casa".into())
    );
    outra["versao"] = 2.into();
    outra.as_object_mut().unwrap().remove("areas");
    let (_, v) = b.pede(0, Gerencia, "PUT", &rota, Some(outra.clone())).await;
    assert_eq!(v["areas"], json!(["podologia"]), "quem não manda não muda");
    outra["versao"] = 3.into();
    outra["areas"] = json!([]);
    b.pede(0, Gerencia, "PUT", &rota, Some(outra.clone())).await;
    assert!(
        nomes(&b, Gerencia, "/documentos/modelos?area=nutricao")
            .await
            .1
            .contains(&"Orientação da casa".into())
    );
    outra["areas"] = json!(["astrologia"]);
    let r = b.pede(0, Gerencia, "PUT", &rota, Some(outra)).await;
    assert_eq!(codigo(&r), (422, "area_desconhecida"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_papel_do_animal_fala_dele_e_quem_assina_e_o_tutor(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, 0, &["veterinaria"]).await;
    conselho(&b, "CRMV 1234 SP").await;
    vira_animal(&b).await;
    let termo = folha(&b, "veterinaria", "Termo de cirurgia e anestesia").await;
    let (st, d) = b.doc(Profissional, &termo, json!({})).await;
    assert_eq!(st, StatusCode::CREATED, "{d}");
    let t = d["texto"].as_str().unwrap();
    for x in [
        "Animal: Pipoca",
        "Espécie: cão. Raça: não informada. Sexo: fêmea, castrada. Idade: 3 anos e 2 meses.",
        "Microchip: não informado. Peso: 8,4 kg.",
        "Responsável: Otto Lemos, CPF 529.982.247-25, Rua das Figueiras, 8.",
    ] {
        assert!(t.contains(x), "{x}\n{t}");
    }
    let falta: Vec<&str> = d["faltam"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert_eq!(falta, ["cirurgia", "anestesia", "riscos", "jejum e remédios", "observações do responsável"]);
    let campos: serde_json::Map<String, Value> =
        falta.iter().map(|f| ((*f).to_owned(), json!("combinado"))).collect();
    let rota = format!("/documentos/{}", d["id"].as_str().unwrap());
    let (st, d) =
        b.pede(0, Profissional, "PUT", &rota, Some(json!({ "versao": d["versao"], "campos": campos }))).await;
    assert_eq!(st, StatusCode::OK, "{d}");
    let (st, rascunho) = b.papel(0, Profissional, &format!("{rota}/papel")).await;
    assert_eq!(st, StatusCode::OK);
    assert!(rascunho.contains("Otto Lemos") && rascunho.contains("Responsável pelo animal"), "{rascunho}");
    let (st, d) = b.emite(Profissional, &d, json!({})).await;
    assert_eq!((st, &d["situacao"]), (StatusCode::OK, &json!("aguarda_paciente")), "{d}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn toda_folha_pronta_sai_no_papel(dono: PgPool) {
    let b = banca(dono).await;
    vira_animal(&b).await;
    for a in nucleo::areas::AREAS {
        areas_da(&b, 0, &[a.id]).await;
        let (_, l) = b.pede(0, Gerencia, "GET", &format!("/documentos/modelos?area={}", a.id), None).await;
        for m in l["itens"].as_array().unwrap() {
            let cargo =
                if m["assina"] == "recepcao" || m["assina"] == "paciente" { Recepcao } else { Profissional };
            let campos: serde_json::Map<String, Value> = [&m["perguntas"], &m["sozinhos"]]
                .iter()
                .flat_map(|l| l.as_array().unwrap().clone())
                .map(|p| {
                    // O que tem forma certa vai na forma certa; o resto é texto livre.
                    let n = p.as_str().unwrap().to_owned();
                    let v = match n.as_str() {
                        "hora de chegada" => "08:00",
                        "hora de saída" => "09:00",
                        "dias de afastamento" => "2",
                        x if x.starts_with("cpf") || x.starts_with("CPF") => "529.982.247-25",
                        x if x.starts_with("data") || x.starts_with("dia do") => "10/12/2026",
                        _ => "ok",
                    };
                    (n, json!(v))
                })
                .collect();
            let (st, d) = b.doc(cargo, m["id"].as_str().unwrap(), Value::Object(campos)).await;
            assert_eq!(st, StatusCode::CREATED, "{}: {d}", m["nome"]);
            assert_eq!(d["faltam"], json!([]), "{}", m["nome"]);
            let (st, d) = b.emite(cargo, &d, json!({})).await;
            assert_eq!(st, StatusCode::OK, "{}: {d}", m["nome"]);
        }
    }
}

async fn preconsulta(b: &Prova, area: &str) -> (Celular, uuid::Uuid, Value) {
    areas_da(b, 0, &[area]).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let (cel, v) = b.aberto(Recepcao, "preconsulta", c).await;
    (cel, c, v["preconsulta"].clone())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_area_pergunta_o_seu_antes_de_chegar(dono: PgPool) {
    let b = banca(dono).await;
    let (_, _, v) = preconsulta(&b, "medica").await;
    assert_eq!((&v["perguntas"], &v["apoio"], &v["area"]), (&json!([]), &json!(null), &json!("medica")));
    let (mut cel, c, v) = preconsulta(&b, "psicologia").await;
    let numeros: Vec<&Value> =
        v["apoio"]["telefones"].as_array().unwrap().iter().map(|t| &t["numero"]).collect();
    assert_eq!(numeros, ["188", "192"]);
    assert_eq!(v["perguntas"][0]["id"], "trouxe");
    let mut manda = async |metodo, rota: &str, v| {
        let r = b.celular(&mut cel, metodo, rota, v).await;
        (r.0, r.1)
    };
    let r = manda(
        "PUT",
        "/p/preconsulta",
        json!({ "versao": 0, "respostas": { "perguntas": { "ja_fez": "talvez" } } }),
    )
    .await;
    assert_eq!(codigo(&r), (422, "resposta_invalida"));
    let tudo = json!({ "dados_certos": true, "alergia": "nao", "sem_remedio": true, "autorizacao": { "nome": "Nair Coelho" }, "chamar": "Nair",
        "perguntas": { "trouxe": "Ando sem dormir", "ja_fez": true, "peso": 4 } });
    let ida = json!({ "versao": 0, "respostas": tudo });
    let (st, v) = manda("PUT", "/p/preconsulta", ida.clone()).await;
    assert_eq!((st, &v["faltam"]), (StatusCode::OK, &json!([])), "{v}");
    assert_eq!(manda("PUT", "/p/preconsulta", ida).await, (st, v), "o mesmo envio de novo");
    // Antes de enviar, a equipe não vê.
    let rota = format!("/preconsultas/{c}");
    assert_eq!(b.pede(0, Profissional, "GET", &rota, None).await.1["perguntas"], json!(null));
    assert_eq!(manda("POST", "/p/preconsulta/enviar", json!({})).await.0, StatusCode::OK);
    let (_, q) = b.pede(0, Profissional, "GET", &rota, None).await;
    assert_eq!(
        q["perguntas"],
        json!([
            { "id": "trouxe", "pergunta": "O que trouxe você até aqui? Escreva só o que quiser contar agora.", "resposta": "Ando sem dormir", "valor": "Ando sem dormir" },
            { "id": "ja_fez", "pergunta": "Já fez terapia antes?", "resposta": "Sim", "valor": true }
        ])
    );
    assert_eq!(b.pede(1, Profissional, "GET", &rota, None).await.0, StatusCode::NOT_FOUND);
    // O que ela respondeu volta para a tela dela.
    let (_, v, _) = b.celular(&mut cel, "POST", "/p/abrir", json!({})).await;
    assert_eq!(v["preconsulta"]["respostas"]["perguntas"]["ja_fez"], true);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn da_para_mandar_sem_dizer_o_motivo(dono: PgPool) {
    let b = banca(dono).await;
    for (n, area) in ["medica", "psicologia"].into_iter().enumerate() {
        let (mut cel, _, _) = preconsulta(&b, area).await;
        let r = json!({ "dados_certos": true, "alergia": "nao", "sem_remedio": true, "autorizacao": { "nome": "Nair Coelho" }, "chamar": "Nair" });
        let (_, v, _) =
            b.celular(&mut cel, "PUT", "/p/preconsulta", json!({ "versao": 0, "respostas": r })).await;
        assert_eq!(v["faltam"], json!([]), "{area}: {v}");
        let (st, v, _) = b.celular(&mut cel, "POST", "/p/preconsulta/enviar", json!({})).await;
        assert_eq!((st, &v["enviada"]), (StatusCode::OK, &json!(true)), "{area}: {v}");
        assert_eq!(
            b.conta("select count(*) from preconsultas where enviada_em is not null").await,
            n as i64 + 1
        );
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_link_de_chegada_diz_a_area_o_jeito_o_video_e_o_tutor(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let (_, v) = b.aberto(Recepcao, "chegada", c).await;
    let diz = |v: &Value| ["area", "jeito", "por_video", "tutor"].map(|k| v[k].clone());
    assert_eq!(diz(&v["chegada"]), [json!("medica"), json!("equipe"), json!(false), json!(null)]);

    // Quem atende é da psicologia, numa clínica que começou pela nutrição e não tem recepção.
    areas_da(&b, 0, &["nutricao", "psicologia"]).await;
    conselho(&b, "CRP 12345 SP").await;
    sqlx::raw_sql(
        "update clinica_areas set jeito = 'sozinho'; update tipos_atendimento set por_video = true",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let certo = [json!("psicologia"), json!("sozinho"), json!(true), json!(null)];
    let (mut cel, v) = b.aberto(Recepcao, "chegada", c).await;
    assert_eq!(diz(&v["chegada"]), certo);
    let (st, v, _) = b.celular(&mut cel, "POST", "/p/chegada", json!({})).await;
    assert_eq!((st, diz(&v)), (StatusCode::OK, certo));

    areas_da(&b, 0, &["veterinaria"]).await;
    conselho(&b, "CRMV 1234 SP").await;
    vira_animal(&b).await;
    for assunto in ["chegada", "preconsulta"] {
        let mut cel = b.link(Recepcao, assunto, c).await;
        let (st, v) = b.abre_com(&mut cel, json!({ "telefone_final": "0001" })).await;
        assert_eq!(
            (st, &v["paciente"], &v[assunto]["tutor"]),
            (StatusCode::OK, &json!("Pipoca"), &json!("Otto")),
            "{v}"
        );
        assert_eq!(v[assunto]["area"], "veterinaria");
        assert!(
            !v.to_string().contains("Lemos") && !v.to_string().contains("52998224725"),
            "só o primeiro nome"
        );
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn na_veterinaria_o_termo_fala_do_animal(dono: PgPool) {
    let b = banca(dono).await;
    let (_, _, v) = preconsulta(&b, "veterinaria").await;
    assert!(v["termo"].as_str().unwrap().contains("no prontuário do animal"), "{v}");
    let peso = v["perguntas"].as_array().unwrap().iter().find(|p| p["id"] == "peso").unwrap().clone();
    assert_eq!((&peso["tipo"], &peso["unidade"]), (&json!("numero"), &json!("kg")));
}

/// O endereço da ficha entra no documento que o pede, e a pessoa pode corrigir na hora.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_documento_leva_o_endereco_do_paciente(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, 0, &["veterinaria"]).await;
    conselho(&b, "CRMV 1234 SP").await;
    sqlx::query(
        "insert into pacientes_ficha (clinica_id, paciente_id, rua, numero, cidade, uf) values ($1, $2, 'Rua do Sol', '45', 'Campinas', 'SP') \
         on conflict (clinica_id, paciente_id) do update set (rua, numero, cidade, uf) = (excluded.rua, excluded.numero, excluded.cidade, excluded.uf)",
    )
    .bind(b.casas[0].id)
    .bind(b.casas[0].paciente)
    .execute(&b.dono)
    .await
    .unwrap();
    let modelo = folha(&b, "veterinaria", "Termo de cirurgia e anestesia").await;
    let (_, d) = b.doc(Profissional, &modelo, json!({})).await;
    let rota = format!("/documentos/{}", d["id"].as_str().unwrap());
    let mut c = json!({ "versao": d["versao"], "base": "Mora em [endereço do paciente].", "campos": {} });
    let (st, d) = b.pede(0, Profissional, "PUT", &rota, Some(c.clone())).await;
    assert_eq!((st, &d["texto"]), (StatusCode::OK, &json!("Mora em Rua do Sol, 45, Campinas SP.")), "{d}");
    c["versao"] = d["versao"].clone();
    c["campos"] = json!({ "endereco do paciente": "Rua Nova, 1" });
    let (_, d) = b.pede(0, Profissional, "PUT", &rota, Some(c)).await;
    assert_eq!(d["texto"], "Mora em Rua Nova, 1.", "{d}");
}
