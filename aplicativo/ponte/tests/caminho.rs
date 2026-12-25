//! De ponta a ponta: o programa de verdade, o dcmtk no papel de aparelho e de PACS, e uma Silvea de mentira.

// Os ajudantes destes testes ficam fora de `#[test]`, onde a exceção do clippy.toml não chega.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::needless_pass_by_value)]

mod comum;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};

use chrono::{Local, Utc};
use comum::*;
use dicom_ul::Pdu;
use dicom_ul::association::ClientAssociationOptions;
use dicom_ul::pdu::{PDataValue, PDataValueType};
use ponte::dicom::comando::{self, Comando};
use serde_json::{Value, json};

fn texto(o: &std::process::Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn do_aparelho_ao_prontuario_sem_mudar_um_byte() {
    let s = Silvea::nova(config(porta_livre(), vec![aparelho("US1")]));
    let p = Programa::pareado(&s);
    let r = dcmtk("echoscu", &["-aet", "US1", "-aec", "SILVEA", "127.0.0.1", &p.dicom.to_string()], &[]);
    assert!(r.status.success(), "{}", texto(&r));

    let exames: Vec<_> = (1..=5).map(|n| exame(&p.canto.0, n, EXPLICITO, 64)).collect();
    let r = p.storescu("US1", &["-xe"], &exames);
    assert!(r.status.success(), "{}", texto(&r));
    espera("os cinco exames", || s.chegaram() == 5);
    {
        let d = s.d.lock().unwrap();
        for e in &exames {
            let original = std::fs::read(e).unwrap();
            let c = d.chegaram.iter().find(|c| miolo(&c.corpo) == miolo(&original)).expect("chegou igual");
            assert_eq!((c.campo("origem"), c.campo("aparelho")), ("dicom", "US1"));
            assert_eq!(c.tipo, "application/dicom");
            let o = dicom_object::from_reader(&c.corpo[..]).unwrap();
            assert_eq!(o.meta().transfer_syntax(), EXPLICITO);
        }
    }
    // Confirmado, sai do disco: nesta clínica nada fica guardado.
    espera("a fila esvaziar", || p.na_fila() == 0);

    // O mesmo exame outra vez: o aparelho ouve "recebi", e a Silvea conta um só.
    let r = p.storescu("US1", &["-xe"], &exames[..1]);
    assert!(r.status.success());
    espera("o repetido", || s.d.lock().unwrap().repetidos == 1);
    assert_eq!(s.chegaram(), 5);

    // E a batida conta o que passou.
    espera("a batida contar", || {
        let d = s.d.lock().unwrap();
        d.batidas.last().is_some_and(|b| {
            b["aparelhos"][0]["recebidos"] == 6 && b["fila"] == 0 && b["escuta"]["ae"] == "SILVEA"
        })
    });
    let r = p.ponte(&["status"]);
    assert!(r.status.success() && texto(&r).contains("Clínica Lumiar"), "{}", texto(&r));
    assert!(!registro(&p).contains("Nair"), "nome de paciente não vai para o registro");
}

fn registro(p: &Programa) -> String {
    let v = std::fs::read_dir(p.dados().join("registro")).unwrap().flatten();
    v.map(|a| std::fs::read_to_string(a.path()).unwrap()).collect()
}

#[test]
fn desconhecido_nao_entra_e_a_pessoa_fica_sabendo_por_que() {
    let s = Silvea::nova(config(porta_livre(), vec![aparelho("US1")]));
    let p = Programa::pareado(&s);
    let e = exame(&p.canto.0, 1, EXPLICITO, 16);
    let porta = p.dicom.to_string();
    assert!(!p.storescu("NOVO", &[], std::slice::from_ref(&e)).status.success());
    let r = dcmtk("echoscu", &["-aet", "US1", "-aec", "SILVEIA", "127.0.0.1", &porta], &[]);
    assert!(!r.status.success());
    // Quem não fala DICOM também não derruba nada.
    let mut lixo = TcpStream::connect(("127.0.0.1", p.dicom)).unwrap();
    lixo.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut mentira = TcpStream::connect(("127.0.0.1", p.dicom)).unwrap();
    mentira.write_all(&[1, 0, 0xff, 0xff, 0xff, 0xff]).unwrap();

    let erro_de = |ae: &str| {
        let d = s.d.lock().unwrap();
        let v = d.batidas.last()?["aparelhos"].as_array()?.iter().find(|a| a["ae"] == ae)?["erro"]
            .as_str()?
            .to_owned();
        Some(v)
    };
    espera("o novo aparecer", || erro_de("NOVO").is_some_and(|t| t.contains("quer entrar")));
    espera("o nome trocado", || {
        erro_de("US1").is_some_and(|t| t.contains("chama por outro nome") && t.contains("SILVEIA"))
    });
    let r = p.ponte(&["testar"]);
    assert!(
        !r.status.success() && texto(&r).contains("achou a Ponte, mas chama por outro nome"),
        "{}",
        texto(&r)
    );
    assert_eq!(s.chegaram(), 0);

    // A pessoa aceita na Silvea, e na batida seguinte ele já entra.
    s.d.lock().unwrap().config["aparelhos"].as_array_mut().unwrap().push(aparelho("NOVO"));
    espera("a configuração nova", || p.storescu("NOVO", &[], std::slice::from_ref(&e)).status.success());
    espera("a imagem", || s.chegaram() == 1);

    // O pedido de teste que vem da Silvea volta em palavras.
    s.d.lock().unwrap().pedidos.push(json!({ "id": "q1", "tipo": "testar_aparelho", "alvo_id": "ap-NOVO" }));
    espera("a resposta", || !s.d.lock().unwrap().respostas.is_empty());
    let d = s.d.lock().unwrap();
    assert_eq!((d.respostas[0].0.as_str(), &d.respostas[0].1["certo"]), ("q1", &json!(true)));
}

#[test]
fn sem_internet_e_com_queda_no_meio_nada_se_perde() {
    let s = Silvea::nova(config(porta_livre(), vec![aparelho("CT1")]));
    let mut p = Programa::pareado(&s);
    s.cai();
    let exames: Vec<_> = (1..=12).map(|n| exame(&p.canto.0, n, EXPLICITO, 128)).collect();
    // O aparelho não percebe que a internet caiu.
    assert!(p.storescu("CT1", &[], &exames[..6]).status.success());
    assert_eq!(p.na_fila(), 6);
    espera("a tela dizer", || p.estado()["ligada"] == false);
    p.puxa_a_tomada();
    p.liga();
    // Sem a Silvea, a configuração de antes vale: a porta abre e os aparelhos continuam mandando.
    espera("a porta do DICOM", || p.storescu("CT1", &[], &exames[6..]).status.success());
    assert_eq!(p.estado()["fila"]["esperando"], 12);
    p.puxa_a_tomada();
    s.volta();
    p.liga();
    espera("os doze", || s.chegaram() == 12);
    espera("a fila esvaziar", || p.na_fila() == 0);
    assert_eq!(s.d.lock().unwrap().repetidos, 0);
}

#[test]
fn tomada_no_meio_de_uma_imagem() {
    let s = Silvea::nova(config(porta_livre(), vec![aparelho("CT1")]));
    let mut p = Programa::pareado(&s);
    let e = exame(&p.canto.0, 1, EXPLICITO, 2000);
    let original = std::fs::read(&e).unwrap();
    let entrando = p.dados().join("entrando");
    let mut a = ClientAssociationOptions::new()
        .calling_ae_title("CT1")
        .called_ae_title("SILVEA")
        .with_presentation_context(ULTRASSOM, vec![EXPLICITO])
        .establish(("127.0.0.1", p.dicom))
        .unwrap();
    let id = a.presentation_contexts()[0].id;
    let pedido = Comando {
        classe: ULTRASSOM.into(),
        qual: comando::GUARDA,
        numero: 1,
        tem_dados: true,
        instancia: "2.25.771".into(),
        ..Comando::default()
    };
    let v = PDataValue {
        presentation_context_id: id,
        value_type: PDataValueType::Command,
        is_last: true,
        data: pedido.escreve(),
    };
    a.send(&Pdu::PData { data: vec![v] }).unwrap();
    // Metade da imagem, e a luz cai.
    let mut w = a.send_pdata(id);
    w.write_all(&miolo(&original)[..original.len() / 2]).unwrap();
    let metade = |d: std::fs::DirEntry| d.metadata().is_ok_and(|m| m.len() > 100_000);
    espera("a metade no disco", || std::fs::read_dir(&entrando).unwrap().flatten().any(metade));
    p.puxa_a_tomada();
    w.abandon();
    assert!(a.receive().is_err(), "o aparelho não pode ouvir recebi do que não ficou inteiro no disco");
    assert_eq!(p.na_fila(), 0);
    p.liga();
    assert_eq!(std::fs::read_dir(&entrando).unwrap().count(), 0, "a metade some");
    espera("mandar de novo", || p.storescu("CT1", &[], std::slice::from_ref(&e)).status.success());
    espera("a imagem inteira", || s.chegaram() == 1);
    assert!(miolo(&s.d.lock().unwrap().chegaram[0].corpo) == miolo(&original));
}

#[test]
fn a_silvea_pede_calma_recusa_e_corta_a_chave() {
    let s = Silvea::nova(config(porta_livre(), vec![aparelho("US1")]));
    let p = Programa::pareado(&s);
    let exames: Vec<_> = (1..=3).map(|n| exame(&p.canto.0, n, EXPLICITO, 16)).collect();

    s.d.lock().unwrap().trava = Some((503, "ocupado", Some(1)));
    assert!(p.storescu("US1", &[], &exames[..1]).status.success());
    std::thread::sleep(std::time::Duration::from_millis(700));
    assert_eq!(p.na_fila(), 1);
    s.d.lock().unwrap().trava = None;
    espera("depois da calma", || s.chegaram() == 1);

    s.d.lock().unwrap().trava = Some((422, "arquivo_recusado", None));
    assert!(p.storescu("US1", &[], &exames[1..2]).status.success());
    espera("o recusado", || p.estado()["fila"]["recusados"] == 1);
    assert_eq!(std::fs::read_dir(p.dados().join("recusados")).unwrap().count(), 2, "o arquivo e o motivo");
    s.d.lock().unwrap().trava = None;
    assert!(p.ponte(&["recusados"]).status.success());
    espera("o recusado que voltou", || s.chegaram() == 2);

    s.d.lock().unwrap().chave_cortada = true;
    espera("a chave cair", || p.estado()["chave_vencida"] == true);
    assert!(p.storescu("US1", &[], &exames[2..]).status.success(), "o aparelho não tem nada com isso");
    assert_eq!(p.na_fila(), 1);
    let endereco = format!("http://127.0.0.1:{}", s.porta);
    let r = p.ponte(&["parear", "http://localhost:1", CODIGO]);
    assert!(texto(&r).contains("clínica anterior"), "a imagem não muda de clínica: {}", texto(&r));
    let r = p.ponte(&["parear", &endereco, "ZZZZ9999"]);
    assert!(texto(&r).contains("não vale"), "{}", texto(&r));
    assert!(p.ponte(&["parear", &endereco, CODIGO]).status.success());
    espera("sai depois de parear", || s.chegaram() == 3);
    let r = p.ponte(&["parear", &endereco, CODIGO]);
    assert!(texto(&r).contains("já está pareada"), "{}", texto(&r));
}

fn horario(acesso: &str, nome: &str, modalidade: Value) -> Value {
    json!({
        "acesso": acesso, "estudo_uid": format!("2.25.{}", acesso.trim_start_matches('A')), "pedido_id": null,
        "paciente": { "codigo": "77", "nome": nome, "nascimento": "1968-03-02", "sexo": "F" },
        "comeca_em": Utc::now(), "modalidade": modalidade, "descricao": "Ultrassom de abdômen",
        "profissional": "Dra. Marina Falcão"
    })
}

fn pergunta(p: &Programa, ae: &str, extra: &[&str]) -> String {
    let hoje = Local::now()
        .format("ScheduledProcedureStepSequence[0].ScheduledProcedureStepStartDate=%Y%m%d")
        .to_string();
    let porta = p.dicom.to_string();
    let mut a = vec!["-W", "-aet", ae, "-aec", "SILVEA"];
    let chaves = [
        "PatientName",
        "PatientID",
        "PatientBirthDate",
        "PatientSex",
        "AccessionNumber",
        "StudyInstanceUID",
        "RequestedProcedureDescription",
        "ScheduledProcedureStepSequence[0].Modality",
        "ScheduledProcedureStepSequence[0].ScheduledStationAETitle",
        "ScheduledProcedureStepSequence[0].ScheduledProcedureStepStartTime",
        "ScheduledProcedureStepSequence[0].CommentsOnTheScheduledProcedureStep",
    ];
    for k in chaves.iter().chain([&hoje.as_str()]).chain(extra) {
        a.extend(["-k", k]);
    }
    a.extend(["127.0.0.1", &porta]);
    let r = dcmtk("findscu", &a, &[]);
    assert!(r.status.success(), "{}", texto(&r));
    // O findscu escreve os bytes como vieram: latino e UTF-8 se distinguem aqui.
    let bytes = [r.stdout, r.stderr].concat();
    String::from_utf8(bytes.clone()).unwrap_or_else(|_| bytes.iter().map(|b| char::from(*b)).collect())
}

#[test]
fn a_lista_do_dia_no_aparelho_com_e_sem_internet() {
    let mut us = aparelho("US1");
    us["modalidade"] = json!("US");
    let s = Silvea::nova(config(porta_livre(), vec![us, aparelho("CR1")]));
    s.d.lock().unwrap().itens = vec![
        horario("A100", "José da Conceição", json!("US")),
        horario("A101", "Nair Coelho", json!("DX")),
        horario("A102", "Raul Pimenta", Value::Null),
    ];
    let mut p = Programa::pareado(&s);
    espera("a lista", || p.estado()["lista"]["quantos"] == 3);

    let r = pergunta(&p, "US1", &[]);
    assert!(r.contains("José da Conceição") && r.contains("ISO_IR 100") && r.contains("Raul Pimenta"), "{r}");
    assert!(!r.contains("Nair"), "raio-x não aparece no ultrassom");
    assert!(r.contains("A100") && r.contains("2.25.100") && r.contains("19680302") && r.contains("US1"));

    let r = pergunta(&p, "CR1", &["SpecificCharacterSet=ISO_IR 192", "PatientName=conceicao*"]);
    assert!(r.contains("José da Conceição") && r.contains("ISO_IR 192"), "{r}");
    assert!(!r.contains("Nair"));

    // Sem internet e depois de religar, a lista é a mesma.
    s.cai();
    p.puxa_a_tomada();
    p.liga();
    espera("a porta do DICOM", || TcpStream::connect(("127.0.0.1", p.dicom)).is_ok());
    assert!(pergunta(&p, "US1", &[]).contains("José da Conceição"));

    // A agenda mudou: na batida seguinte o aparelho já vê.
    s.volta();
    {
        let mut d = s.d.lock().unwrap();
        d.itens.remove(0);
        d.versao = 2;
    }
    espera("a lista nova", || p.estado()["lista"]["quantos"] == 2);
    assert!(!pergunta(&p, "US1", &[]).contains("José"));
    assert!(!registro(&p).contains("José"));
}

struct Pacs(std::process::Child);
impl Drop for Pacs {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn copia_para_o_pacs_mesmo_quando_ele_so_aceita_implicito_ou_estava_desligado() {
    let porta_pacs = porta_livre();
    let mut c = config(porta_livre(), vec![aparelho("US1")]);
    c["pacs"] = json!([{ "id": "p1", "nome": "PACS da clínica", "ae": "PACS1", "endereco": "127.0.0.1", "porta": porta_pacs }]);
    c["guarda_dias"] = json!(2);
    let s = Silvea::nova(c);
    let p = Programa::pareado(&s);
    let exames: Vec<_> = (1..=3).map(|n| exame(&p.canto.0, n, EXPLICITO, 32)).collect();
    assert!(p.storescu("US1", &["-xe"], &exames).status.success());
    // O PACS está desligado: a Silvea recebe, e a cópia espera.
    espera("a Silvea", || s.chegaram() == 3);
    espera("o motivo na tela", || {
        p.estado()["pacs"][0]["erro"].as_str().is_some_and(|t| t.contains("ninguém atende"))
    });
    assert_eq!((&p.estado()["fila"]["so_pacs"], &p.estado()["pacs"][0]["esperando"]), (&json!(3), &json!(3)));

    let onde = p.canto.0.join("pacs");
    std::fs::create_dir(&onde).unwrap();
    // `+xi`: só Implicit, como PACS antigo.
    let filho = Command::new("storescp")
        .args(["-aet", "PACS1", "+xi", "-od"])
        .arg(&onde)
        .arg(porta_pacs.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let _pacs = Pacs(filho);
    espera("as cópias", || std::fs::read_dir(&onde).unwrap().count() == 3);
    espera("a fila esvaziar", || p.na_fila() == 0);
    let copia = std::fs::read_dir(&onde).unwrap().flatten().next().unwrap().path();
    let o = dicom_object::open_file(copia).unwrap();
    assert_eq!(o.meta().transfer_syntax(), IMPLICITO);
    let pixels = o.element(dicom_dictionary_std::tags::PIXEL_DATA).unwrap().to_bytes().unwrap().into_owned();
    let igual = exames.iter().any(|e| {
        let d = dicom_object::open_file(e).unwrap();
        *d.element(dicom_dictionary_std::tags::PIXEL_DATA).unwrap().to_bytes().unwrap() == pixels[..]
    });
    assert!(igual, "trocar a etiqueta não muda a imagem");

    let guardados = p.dados().join("enviados").join(Local::now().date_naive().to_string());
    assert_eq!(std::fs::read_dir(guardados).unwrap().count(), 6, "a clínica pediu para guardar dois dias");
    s.d.lock().unwrap().pedidos.push(json!({ "id": "q2", "tipo": "testar_pacs", "alvo_id": "p1" }));
    espera("o teste do PACS", || {
        s.d.lock().unwrap().respostas.iter().any(|(i, r)| i == "q2" && r["certo"] == true)
    });
}

#[test]
fn pasta_so_depois_de_permitida_neste_computador() {
    let canto = Canto::novo();
    let ecg = canto.0.join("ecg");
    std::fs::create_dir_all(ecg.join("Nair Coelho")).unwrap();
    let caminho = ecg.to_str().unwrap();
    let mut c = config(porta_livre(), vec![]);
    c["pastas"] = json!([
        { "id": "pa1", "caminho": caminho, "modalidade": "ECG" },
        { "id": "pa2", "caminho": "/etc", "modalidade": null }
    ]);
    let s = Silvea::nova(c);
    let p = Programa::pareado(&s);
    std::fs::write(ecg.join("Nair Coelho/ecg 1.pdf"), b"%PDF-1.7 um tra\xc3\xa7ado").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(900));
    assert_eq!(s.chegaram(), 0, "ninguém permitiu ainda");
    assert!(!p.ponte(&["pasta", "permitir", "/etc"]).status.success());
    let r = p.ponte(&["pasta", "permitir", caminho]);
    assert!(r.status.success(), "{}", texto(&r));
    espera("o traçado", || s.chegaram() == 1);
    let d = s.d.lock().unwrap();
    let c = &d.chegaram[0];
    assert_eq!(
        (c.campo("origem"), c.campo("nome"), c.campo("pasta")),
        ("pasta", "Nair Coelho/ecg 1.pdf", "pa1")
    );
    assert_eq!(c.tipo, "application/pdf");
}

fn http(porta: u16, pedido: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", porta)).unwrap();
    s.write_all(pedido.as_bytes()).unwrap();
    let mut b = String::new();
    s.read_to_string(&mut b).unwrap();
    b
}

#[test]
fn a_tela_local_so_escuta_a_si_mesma() {
    let s = Silvea::nova(config(porta_livre(), vec![]));
    let mut p = Programa::solto(&s);
    p.liga();
    let porta = p.tela().unwrap();
    let corpo = format!(r#"{{"endereco":"http://127.0.0.1:{}","codigo":"{CODIGO}"}}"#, s.porta);
    let post = |host: &str, mais: &str| {
        let tam = corpo.len();
        http(
            porta,
            &format!(
                "POST /parear HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {tam}\r\n{mais}Connection: close\r\n\r\n{corpo}"
            ),
        )
    };
    let casa = format!("127.0.0.1:{porta}");
    let r = http(porta, "GET /estado HTTP/1.1\r\nHost: maldade.exemplo\r\nConnection: close\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 403"), "{r}");
    assert!(post(&casa, "").starts_with("HTTP/1.1 403"), "sem o cabeçalho da casa");
    assert!(post(&casa, "X-Ponte: 1\r\nOrigin: https://maldade.exemplo\r\n").starts_with("HTTP/1.1 403"));
    let r = http(
        porta,
        &format!(
            "OPTIONS /parear HTTP/1.1\r\nHost: {casa}\r\nOrigin: https://maldade.exemplo\r\nAccess-Control-Request-Headers: x-ponte\r\nConnection: close\r\n\r\n"
        ),
    );
    assert!(!r.to_lowercase().contains("access-control-allow"), "{r}");
    let r = http(porta, &format!("GET / HTTP/1.1\r\nHost: {casa}\r\nConnection: close\r\n\r\n"));
    assert!(r.contains("frame-ancestors 'none'") && r.contains("Silvea Ponte"));
    let r = post(&casa, &format!("X-Ponte: 1\r\nOrigin: http://{casa}\r\n"));
    assert!(r.starts_with("HTTP/1.1 200") && r.contains("Clínica Lumiar"), "{r}");
    assert!(
        !r.contains(CHAVE) && !p.estado().to_string().contains(CHAVE),
        "a chave não aparece em tela nenhuma"
    );
    // Já pareada, a tela não troca de clínica.
    assert!(post(&casa, "X-Ponte: 1\r\n").starts_with("HTTP/1.1 422"));
    // Uma Ponte por pasta.
    let r = p.ponte(&["rodar"]);
    assert!(texto(&r).contains("Já há uma Ponte ligada"), "{}", texto(&r));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let modo = |a: &str| std::fs::metadata(p.dados().join(a)).unwrap().permissions().mode() & 0o777;
        assert_eq!((modo("chave"), modo("fila"), modo("pareado.json")), (0o600, 0o700, 0o600));
    }
}

#[test]
fn aparelho_que_so_oferece_jpeg_2000_recebe_um_conselho() {
    let s = Silvea::nova(config(porta_livre(), vec![aparelho("US1")]));
    let p = Programa::pareado(&s);
    let abre = |formatos: Vec<&'static str>| {
        ClientAssociationOptions::new()
            .calling_ae_title("US1")
            .called_ae_title("SILVEA")
            .with_presentation_context(ULTRASSOM, formatos)
            .establish(("127.0.0.1", p.dicom))
    };
    assert!(abre(vec!["1.2.840.10008.1.2.4.90"]).is_err());
    espera("o conselho", || {
        p.estado()["aparelhos"][0]["erro"]
            .as_str()
            .is_some_and(|t| t.contains("JPEG 2000") && t.contains("JPEG Baseline"))
    });
    // Oferecendo os dois, fica o sem perda, seja qual for a ordem.
    let a = abre(vec!["1.2.840.10008.1.2.4.50", EXPLICITO]).unwrap();
    assert_eq!(a.presentation_contexts()[0].transfer_syntax, EXPLICITO);
    a.release().unwrap();
    espera("a queixa sair", || p.estado()["aparelhos"][0]["erro"].is_null());
}
