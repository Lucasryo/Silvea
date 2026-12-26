//! O certificado com que a clínica se apresenta ao banco dela.
#![allow(clippy::unwrap_used)]

use std::process::Command;

use assinatura::{ligacao::le, teste};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nucleo::{Erro, saida::serve_para_se_apresentar};

fn b64(t: &[u8]) -> String {
    STANDARD.encode(t)
}
#[allow(clippy::needless_pass_by_value)]
fn codigo<T>(r: Result<T, Erro>) -> &'static str {
    match r {
        Err(Erro::Invalido { codigo, .. }) => codigo,
        _ => "passou",
    }
}
/// Um par feito na hora, como o que o banco dá para baixar. Curva elíptica, para não ser só RSA.
fn par(nome: &str) -> (Vec<u8>, Vec<u8>) {
    let pasta = std::env::temp_dir().join(format!("silvea-par-{}-{nome}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let certo = Command::new("openssl")
        .args("req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 30 -keyout c.key -out c.crt -addext basicConstraints=critical,CA:false -subj".split(' '))
        .arg(format!("/CN={nome}"))
        .current_dir(&pasta)
        .output()
        .unwrap();
    assert!(certo.status.success(), "{}", String::from_utf8_lossy(&certo.stderr));
    let r = (std::fs::read(pasta.join("c.crt")).unwrap(), std::fs::read(pasta.join("c.key")).unwrap());
    std::fs::remove_dir_all(&pasta).unwrap();
    r
}

#[tokio::test]
async fn abre_o_pfx_e_o_par_de_arquivos() {
    let c = teste::cadeia();
    for pfx in [&c.empresa, &c.pessoa_antigo, &c.curva] {
        let a = le(&[b64(pfx)], teste::SENHA).await.unwrap();
        assert!(!a.titular.is_empty() && serve_para_se_apresentar(a.pem.as_bytes()), "{}", a.titular);
    }
    let (crt, chave) = par("Lumiar");
    // Em qualquer ordem, ou os dois num arquivo só.
    for arquivos in [
        vec![b64(&crt), b64(&chave)],
        vec![b64(&chave), b64(&crt)],
        vec![b64(&[crt.clone(), chave.clone()].concat())],
    ] {
        let a = le(&arquivos, "").await.unwrap();
        assert_eq!(a.titular, "Lumiar");
        assert!(serve_para_se_apresentar(a.pem.as_bytes()));
    }
}

#[tokio::test]
async fn o_que_nao_serve_diz_o_porque() {
    let c = teste::cadeia();
    let (crt, chave) = par("Lumiar");
    let (outro, _) = par("Outra");
    assert_eq!(codigo(le(&[b64(&c.empresa)], "errada").await), "senha_do_arquivo");
    assert_eq!(codigo(le(&[b64(&c.vencido)], teste::SENHA).await), "certificado_vencido");
    for arquivos in [
        vec![],
        vec![b64(&crt)],
        vec![b64(&chave)],
        vec![b64(b"nada")],
        vec!["%".into()],
        vec![b64(&vec![0; 60_000])],
    ] {
        assert_eq!(codigo(le(&arquivos, "").await), "certificado_invalido");
    }
    let trocado = le(&[b64(&outro), b64(&chave)], "").await.unwrap();
    assert!(!serve_para_se_apresentar(trocado.pem.as_bytes()), "a chave é de outro certificado");
}
