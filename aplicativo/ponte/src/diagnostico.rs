//! Testar: o que está certo e o que está errado, em palavras de quem está no consultório.

use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use serde::Serialize;

use crate::dicom::pacs as rede_pacs;
use crate::nuvem::{Aparelho, Visto};
use crate::ponte::{Ponte, meu_ip};

#[derive(Debug, Clone, Serialize)]
pub struct Passo {
    pub nome: String,
    pub certo: bool,
    pub texto: String,
}

fn passo(nome: impl Into<String>, (certo, texto): (bool, String)) -> Passo {
    Passo { nome: nome.into(), certo, texto }
}

/// Tudo, na ordem em que se conserta: primeiro a Silvea, depois este computador, depois cada aparelho.
pub fn tudo(p: &Arc<Ponte>) -> Vec<Passo> {
    let mut v = vec![passo("Silvea", silvea(p))];
    let Some(c) = p.config() else { return v };
    v.push(passo("Este computador", escuta(p, &c.ae, c.porta)));
    v.push(passo("Fila", fila(p)));
    // Aparelho desligado leva segundos para não responder: todos ao mesmo tempo.
    std::thread::scope(|s| {
        let aparelhos: Vec<_> = c
            .aparelhos
            .iter()
            .filter(|a| a.aceito)
            .map(|a| (a.nome.clone(), s.spawn(|| aparelho(p, &a.id))))
            .chain(c.pacs.iter().map(|x| (x.nome.clone(), s.spawn(|| pacs(p, &x.id)))))
            .collect();
        for (nome, linha) in aparelhos {
            v.push(passo(nome, linha.join().unwrap_or((false, "O teste tropeçou. Tente de novo.".into()))));
        }
    });
    if c.aparelhos.iter().all(|a| !a.aceito) {
        let t = "Nenhum aparelho aceito ainda. No aparelho, cadastre a Ponte como destino e mande um teste (C-ECHO).";
        v.push(passo("Aparelhos", (false, t.into())));
    }
    let permitidas = p.guarda.permitidas();
    for x in &c.pastas {
        let r = if !permitidas.contains(&x.caminho) {
            (false, "Falta permitir esta pasta neste computador. O botão está nesta tela.".into())
        } else {
            match std::fs::read_dir(&x.caminho) {
                Ok(_) => (true, "A Ponte lê esta pasta.".into()),
                Err(e) => (false, crate::pasta::explica(&e)),
            }
        };
        v.push(passo(format!("Pasta {}", x.caminho), r));
    }
    v
}

fn silvea(p: &Arc<Ponte>) -> (bool, String) {
    match p.bate() {
        Err(e) => (false, e.to_string()),
        Ok(()) => {
            let r = p.retrato();
            let min = r.relogio_s / 60;
            if min.abs() >= 3 {
                let lado = if min > 0 { "adiantado" } else { "atrasado" };
                let t = format!(
                    "Ligada, mas o relógio deste computador está {} minutos {lado}. Acerte a hora: a lista do dia depende dela.",
                    min.abs()
                );
                return (false, t);
            }
            let clinica = r.pareado.map(|x| x.clinica).unwrap_or_default();
            (true, format!("Ligada com {clinica}."))
        }
    }
}

fn escuta(p: &Ponte, ae: &str, porta: u16) -> (bool, String) {
    if let Some(e) = p.retrato().escuta_erro {
        return (false, e);
    }
    let ip = meu_ip();
    let aqui: Option<IpAddr> = ip.parse().ok();
    let abre = aqui
        .and_then(|i| TcpStream::connect_timeout(&SocketAddr::new(i, porta), Duration::from_secs(2)).ok());
    if abre.is_none() {
        return (false, format!("A porta {porta} não atendeu nem daqui. Reinicie a Ponte."));
    }
    let t = format!(
        "Esperando os aparelhos. No aparelho, o destino é: nome {ae}, endereço {ip}, porta {porta}. Se um aparelho não \
         chega aqui, veja se o firewall deste computador libera a porta {porta}."
    );
    (true, t)
}

fn fila(p: &Ponte) -> (bool, String) {
    let r = p.fila.resumo();
    if r.recusados > 0 {
        let t = format!(
            "{} na pasta de recusados. A Silvea disse por quê, e eles não se perderam.",
            conta(r.recusados)
        );
        return (false, t);
    }
    match r.mais_velha_em {
        None => (true, "Nada esperando.".into()),
        Some(d) if (Utc::now() - d).num_minutes() < 10 => {
            (true, format!("{} saindo agora.", conta(r.esperando)))
        }
        Some(d) => (false, format!("{} esperando há {}.", conta(r.esperando), ha(d))),
    }
}

fn conta(n: usize) -> String {
    if n == 1 { "1 arquivo".into() } else { format!("{n} arquivos") }
}

fn ha(d: chrono::DateTime<Utc>) -> String {
    let m = (Utc::now() - d).num_minutes();
    match m {
        0 => "menos de um minuto".into(),
        1 => "1 minuto".into(),
        2..=119 => format!("{m} minutos"),
        120..=2879 => format!("{} horas", m / 60),
        _ => format!("{} dias", m / 1440),
    }
}

/// O aparelho não atende a Ponte, é ele quem procura. Então o teste junta o que ele já tentou com o que a rede mostra.
pub fn aparelho(p: &Ponte, id: &str) -> (bool, String) {
    let c = p.config().unwrap_or_default();
    let Some(a) = c.aparelhos.iter().find(|a| a.id == id) else {
        return (false, "Este aparelho ainda não chegou à configuração da Ponte. Espere meio minuto.".into());
    };
    let vivo = a.ip.as_deref().and_then(|i| i.trim().parse().ok()).map(vivo);
    julga(a, &p.vistos(), vivo, &c.ae, &meu_ip(), c.porta)
}

fn julga(
    a: &Aparelho,
    vistos: &[Visto],
    vivo: Option<bool>,
    ae: &str,
    ip: &str,
    porta: u16,
) -> (bool, String) {
    let destino = format!("No aparelho, o destino é: nome {ae}, endereço {ip}, porta {porta}.");
    let do_ip = |v: &&Visto| a.ip.as_deref().is_none_or(|i| i.trim() == v.ip);
    let dele = vistos.iter().filter(|v| v.ae == a.ae.trim()).filter(do_ip).max_by_key(|v| v.visto_em);
    if let Some(v) = dele {
        if let Some(e) = &v.erro {
            return (false, e.clone());
        }
        let quantos = match v.recebidos {
            0 => "e ainda não mandou imagem".to_owned(),
            1 => "e já mandou 1 imagem".into(),
            n => format!("e já mandou {n} imagens"),
        };
        return (true, format!("Falou com a Ponte há {}, {quantos}.", ha(v.visto_em)));
    }
    // Do mesmo endereço, mas com outro nome: o erro mais comum de instalação.
    let outro = vistos
        .iter()
        .filter(|v| a.ip.as_deref().is_some_and(|i| i.trim() == v.ip))
        .max_by_key(|v| v.visto_em);
    if let Some(v) = outro {
        let t = format!(
            "O aparelho achou a Ponte, mas se apresenta com outro nome: ele diz \"{}\", e na Silvea está \"{}\". Acerte um dos dois.",
            v.ae, a.ae
        );
        return (false, t);
    }
    if let Some(v) = vistos.iter().filter(|v| v.ae == a.ae.trim()).max_by_key(|v| v.visto_em) {
        let t = format!(
            "Ele bateu aqui vindo de {}, e não do endereço cadastrado. Acerte o endereço na Silvea.",
            v.ip
        );
        return (false, t);
    }
    let t = match vivo {
        Some(true) => format!("Está ligado na rede, mas ainda não procurou a Ponte. {destino}"),
        Some(false) => format!("Não respondeu na rede. Veja se está ligado e no mesmo roteador. {destino}"),
        None => format!("Ainda não procurou a Ponte. {destino}"),
    };
    (false, t)
}

/// Porta fechada também é resposta: quem recusa está ligado.
fn vivo(ip: IpAddr) -> bool {
    [104, 11112, 80].into_iter().any(|porta| {
        match TcpStream::connect_timeout(&SocketAddr::new(ip, porta), Duration::from_millis(1500)) {
            Ok(_) => true,
            Err(e) => e.kind() == io::ErrorKind::ConnectionRefused,
        }
    })
}

pub fn pacs(p: &Ponte, id: &str) -> (bool, String) {
    let c = p.config().unwrap_or_default();
    let Some(x) = c.pacs.iter().find(|x| x.id == id) else {
        return (false, "Este PACS ainda não chegou à configuração da Ponte. Espere meio minuto.".into());
    };
    let r = rede_pacs::eco(&c.ae, x);
    p.pacs_viu(id, r.clone().err());
    match r {
        Ok(()) => (true, format!("O PACS atendeu como \"{}\". As cópias vão para ele.", x.ae)),
        Err(e) => (false, e),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn diz_o_que_esta_errado_em_palavras() {
        let a =
            Aparelho { ae: "US1".into(), ip: Some("10.0.0.5".into()), aceito: true, ..Aparelho::default() };
        let v = |ae: &str, ip: &str, erro: Option<&str>| Visto {
            ae: ae.into(),
            ip: ip.into(),
            visto_em: Utc::now(),
            recebidos: 2,
            erro: erro.map(Into::into),
        };
        let j = |vs: &[Visto], vivo| julga(&a, vs, vivo, "SILVEA", "10.0.0.2", 11112);
        assert_eq!(
            j(&[v("US1", "10.0.0.5", None)], None),
            (true, "Falou com a Ponte há menos de um minuto, e já mandou 2 imagens.".into())
        );
        assert!(j(&[v("US1", "10.0.0.5", Some("torto"))], None).1.contains("torto"));
        assert!(j(&[v("ULTRA", "10.0.0.5", None)], None).1.contains("outro nome: ele diz \"ULTRA\""));
        assert!(j(&[v("US1", "10.0.0.8", None)], None).1.contains("vindo de 10.0.0.8"));
        assert!(j(&[], Some(true)).1.contains("Está ligado na rede"));
        assert!(j(&[], Some(false)).1.contains("Não respondeu"));
    }
}
