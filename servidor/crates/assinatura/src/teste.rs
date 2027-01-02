//! Cadeia inventada para teste: raiz, autoridade, pessoa com CPF inventado e empresa com CNPJ inventado. Feita na
//! hora pelo `openssl` da máquina, numa pasta que some no fim. Nada disto vai para o repositório nem para o programa.
#![allow(clippy::unwrap_used, clippy::panic, missing_docs)]

use std::{
    collections::HashMap,
    fs,
    io::{Read as _, Write as _},
    net::TcpListener,
    path::PathBuf,
    process::Command,
    sync::{Arc, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const SENHA: &str = "senha do arquivo";
pub const CPF: &str = "11144477735";
pub const OUTRO_CPF: &str = "52998224725";
pub const CNPJ: &str = "12345678000195";

pub struct Cadeia {
    pub raiz_pem: String,
    /// Protegido com AES-256, como se faz hoje.
    pub pessoa: Vec<u8>,
    /// Protegido com RC2 de 40 bits e 3DES, como faziam as emissoras.
    pub pessoa_antigo: Vec<u8>,
    /// Chave de 4096 bits.
    pub pessoa_4096: Vec<u8>,
    pub empresa: Vec<u8>,
    pub vencido: Vec<u8>,
    /// De uma raiz que ninguém conhece.
    pub de_fora: Vec<u8>,
    /// Chave de curva elíptica.
    pub curva: Vec<u8>,
    /// Da autoridade certa, mas o certificado não é de quem assina: só cifra, é autoridade, ou exige o que não conhecemos.
    pub nao_assinam: Vec<Vec<u8>>,
    /// Com o nome certo e a cadeia errada: autoridade falsa, vencida, ou uma pessoa fazendo papel de autoridade.
    pub mal_emitidos: Vec<Vec<u8>>,
    pub nuvem: DaNuvem,
}

/// Os que moram num prestador: saem só os certificados, em PEM. Todos usam a mesma chave, para não custar tempo.
pub struct DaNuvem {
    pub chave_pem: String,
    /// `certo`, `outro` (de outra pessoa), `empresa`, `vencido`, `de_fora`, `revogado`, `sem_lista`, `lista_velha`,
    /// `lista_falsa`, `lista_lenta`, e pelo que há com quem emitiu: `de_cancelada`, `de_sem_lista`.
    pub certificados: HashMap<&'static str, String>,
}

/// As listas de revogados das autoridades inventadas, num endereço deste computador. Vive o quanto durar o processo.
fn publica(porta: TcpListener, listas: HashMap<String, Vec<u8>>) {
    std::thread::spawn(move || {
        let listas = Arc::new(listas);
        for mut c in porta.incoming().flatten() {
            let listas = Arc::clone(&listas);
            std::thread::spawn(move || {
                let mut b = [0; 2048];
                let n = c.read(&mut b).unwrap_or(0);
                let t = String::from_utf8_lossy(&b[..n]).into_owned();
                let qual = t.split(' ').nth(1).unwrap_or_default();
                if qual == "/lenta.crl" {
                    std::thread::sleep(Duration::from_secs(60));
                }
                let (st, corpo) = listas.get(qual).map_or(("404 Not Found", &[][..]), |l| ("200 OK", l));
                let topo =
                    format!("HTTP/1.1 {st}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", corpo.len());
                let _ = c.write_all(topo.as_bytes()).and_then(|()| c.write_all(corpo));
            });
        }
    });
}

fn openssl(pasta: &PathBuf, args: &str) {
    // Aspas simples juntam o que tem espaço.
    let mut lista = vec![];
    for (i, p) in args.split('\'').enumerate() {
        if i % 2 == 1 {
            lista.push(p.to_owned())
        } else {
            lista.extend(p.split_whitespace().map(str::to_owned))
        }
    }
    let s = Command::new("openssl").args(&lista).current_dir(pasta).output().unwrap();
    assert!(s.status.success(), "openssl {args}\n{}", String::from_utf8_lossy(&s.stderr));
}

const CONFIGURA: &str = "
[req]
distinguished_name = dn
[dn]
[ca]
basicConstraints = critical, CA:true
keyUsage = critical, keyCertSign, cRLSign
subjectKeyIdentifier = hash
[pessoa]
basicConstraints = CA:false
keyUsage = critical, digitalSignature, nonRepudiation, keyEncipherment
extendedKeyUsage = clientAuth, emailProtection
subjectAltName = @nome_pessoa
[nome_pessoa]
otherName.1 = 2.16.76.1.3.1;OCT:1203196811144477735000000000000000000000000000
otherName.2 = 2.16.76.1.3.6;OCT:000000000000
email.1 = pessoa@exemplo.invalid
[so_cifra]
basicConstraints = CA:false
keyUsage = critical, keyEncipherment
[ca_que_assina]
basicConstraints = critical, CA:true
keyUsage = critical, digitalSignature, keyCertSign
[estranha]
basicConstraints = CA:false
keyUsage = critical, digitalSignature
1.2.3.4.5 = critical, DER:0500
[empresa]
basicConstraints = CA:false
keyUsage = critical, digitalSignature, nonRepudiation, keyEncipherment
subjectAltName = @nome_empresa
[nome_empresa]
otherName.1 = 2.16.76.1.3.3;OCT:12345678000195
otherName.2 = 2.16.76.1.3.2;OCT:SOFIA LINS
";

fn faz() -> Cadeia {
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let pasta = std::env::temp_dir().join(format!("silvea-cadeia-{}-{agora}", std::process::id()));
    fs::create_dir_all(&pasta).unwrap();
    let porta = TcpListener::bind("127.0.0.1:0").unwrap();
    let onde = format!("http://{}", porta.local_addr().unwrap());
    // Cada autoridade diz onde está a lista de quem a emitiu, que é a raiz.
    let uma = |nome: &str, lista: &str| {
        format!(
            "[{nome}]\nbasicConstraints = critical, CA:true\nkeyUsage = critical, keyCertSign, cRLSign\n\
             subjectKeyIdentifier = hash\ncrlDistributionPoints = URI:{onde}/{lista}.crl\n"
        )
    };
    let autoridades = [uma("ca_com_lista", "da_raiz"), uma("ca_sem_lista", "nenhuma")].concat();
    fs::write(pasta.join("c.cnf"), format!("{CONFIGURA}{autoridades}")).unwrap();
    let p = &pasta;
    for raiz in ["raiz", "fora"] {
        openssl(
            p,
            &format!(
                "req -x509 -newkey rsa:2048 -nodes -sha512 -config c.cnf -extensions ca -days 3650 -subj '/C=BR/O=Teste/CN=AC Raiz Inventada {raiz}' -keyout {raiz}.key -out {raiz}.pem"
            ),
        );
    }
    let assina = |nome: &str, chave: &str, titular: &str, ext: &str, pai: &str, dias: &str| {
        openssl(
            p,
            &format!(
                "req -new {chave} -nodes -config c.cnf -utf8 -subj '{titular}' -keyout {nome}.key -out {nome}.csr"
            ),
        );
        openssl(
            p,
            &format!(
                "x509 -req -in {nome}.csr -CA {pai}.pem -CAkey {pai}.key -CAcreateserial -sha256 {dias} -extfile c.cnf -extensions {ext} -out {nome}.pem"
            ),
        );
    };
    let rsa = "-newkey rsa:2048";
    let marina = "/C=BR/O=ICP-Teste/CN=MARINA FALCÃO:11144477735";
    assina("ac", rsa, "/C=BR/O=Teste/CN=AC Inventada para Teste", "ca_com_lista", "raiz", "-days 3000");
    assina("pessoa", rsa, marina, "pessoa", "ac", "-days 365");
    assina("p4096", "-newkey rsa:4096", marina, "pessoa", "ac", "-days 365");
    assina("curva", "-newkey ec -pkeyopt ec_paramgen_curve:P-256", marina, "pessoa", "ac", "-days 365");
    assina(
        "empresa",
        rsa,
        "/C=BR/O=ICP-Teste/CN=LUMIAR CLINICA LTDA:12345678000195",
        "empresa",
        "ac",
        "-days 365",
    );
    assina("fora1", rsa, marina, "pessoa", "fora", "-days 365");
    // O `openssl x509` desta versão não assina para trás: dias negativos dão um certificado já vencido.
    assina("vencido", rsa, marina, "pessoa", "ac", "-days -1");
    // Daqui para baixo a chave é a da pessoa: criar outra custa tempo e não muda o que se confere.
    let ja = "-key pessoa.key";
    for ext in ["so_cifra", "ca_que_assina", "estranha"] {
        assina(ext, ja, marina, ext, "ac", "-days 365");
    }
    let ac = "/C=BR/O=Teste/CN=AC Inventada para Teste";
    assina("ac_falsa", ja, ac, "ca", "fora", "-days 3000");
    assina(
        "ac_cancelada",
        ja,
        "/C=BR/O=Teste/CN=AC Cancelada para Teste",
        "ca_com_lista",
        "raiz",
        "-days 3000",
    );
    assina(
        "ac_sem_lista",
        ja,
        "/C=BR/O=Teste/CN=AC Sem Lista para Teste",
        "ca_sem_lista",
        "raiz",
        "-days 3000",
    );
    assina("ac_vencida", ja, "/C=BR/O=Teste/CN=AC Vencida para Teste", "ca", "raiz", "-days -1");
    for pai in ["ac_falsa", "ac_vencida", "pessoa"] {
        assina(&format!("por_{pai}"), ja, marina, "pessoa", pai, "-days 365");
    }
    fs::write(
        p.join("cadeia.pem"),
        fs::read_to_string(p.join("ac.pem")).unwrap() + &fs::read_to_string(p.join("raiz.pem")).unwrap(),
    )
    .unwrap();
    let pfx = |nome: &str, sai: &str, jeito: &str| {
        openssl(
            p,
            &format!(
                "pkcs12 -export -in {nome}.pem -inkey {nome}.key -certfile cadeia.pem {jeito} -passout 'pass:{SENHA}' -out {sai}.pfx"
            ),
        );
        fs::read(p.join(format!("{sai}.pfx"))).unwrap()
    };
    // Os que vão junto no arquivo, para a recusa ser pela regra e não por faltar um deles.
    let com = |nome: &str, mais: &str| {
        let junto = ["ac", "raiz", mais].map(|n| fs::read_to_string(p.join(format!("{n}.pem"))).unwrap());
        fs::write(p.join("mais.pem"), junto.concat()).unwrap();
        openssl(
            p,
            &format!(
                "pkcs12 -export -in {nome}.pem -inkey pessoa.key -certfile mais.pem -passout 'pass:{SENHA}' -out {nome}.pfx"
            ),
        );
        fs::read(p.join(format!("{nome}.pfx"))).unwrap()
    };
    let nuvem = {
        let davi = "/C=BR/O=ICP-Teste/CN=DAVI ARANTES:52998224725";
        let lumiar = "/C=BR/O=ICP-Teste/CN=LUMIAR CLINICA LTDA:12345678000195";
        let mut certificados = HashMap::new();
        for (nome, lista, titular, nome_dele, pai, dias) in [
            ("certo", "boa", marina, "nome_pessoa", "ac", "-days 365"),
            ("outro", "boa", davi, "nome_davi", "ac", "-days 365"),
            ("empresa", "boa", lumiar, "nome_empresa", "ac", "-days 365"),
            ("vencido", "boa", marina, "nome_pessoa", "ac", "-days -1"),
            ("de_fora", "boa", marina, "nome_pessoa", "fora", "-days 365"),
            ("revogado", "revogada", marina, "nome_pessoa", "ac", "-days 365"),
            ("sem_lista", "nenhuma", marina, "nome_pessoa", "ac", "-days 365"),
            ("lista_velha", "velha", marina, "nome_pessoa", "ac", "-days 365"),
            ("lista_falsa", "falsa", marina, "nome_pessoa", "ac", "-days 365"),
            ("lista_lenta", "lenta", marina, "nome_pessoa", "ac", "-days 365"),
            ("de_cancelada", "da_cancelada", marina, "nome_pessoa", "ac_cancelada", "-days 365"),
            ("de_sem_lista", "da_sem_lista", marina, "nome_pessoa", "ac_sem_lista", "-days 365"),
        ] {
            let ext = format!(
                "[n_{nome}]\nbasicConstraints = CA:false\nkeyUsage = critical, digitalSignature, nonRepudiation\n\
                 subjectAltName = @{nome_dele}\ncrlDistributionPoints = URI:{onde}/{lista}.crl\n"
            );
            let davi = "[nome_davi]\notherName.1 = 2.16.76.1.3.1;OCT:1203196852998224725000000000000000000000000000\n";
            fs::write(p.join("c.cnf"), format!("{CONFIGURA}{davi}{ext}")).unwrap();
            let arquivo = format!("n_{nome}");
            assina(&arquivo, ja, titular, &arquivo, pai, dias);
            // Com a autoridade junto, porque a inventada não está entre as que o programa traz.
            let junto: String = [arquivo.as_str(), if pai == "fora" { "ac" } else { pai }]
                .map(|n| fs::read_to_string(p.join(format!("{n}.pem"))).unwrap())
                .concat();
            certificados.insert(nome, junto);
        }
        for (arquivo, lista) in [("l.cnf", "index.txt"), ("raiz.cnf", "raiz.txt")] {
            let c = format!(
                "[ca]\ndefault_ca = d\n[d]\ndatabase = {lista}\ndefault_md = sha256\ndefault_crl_days = 7\n"
            );
            fs::write(p.join(arquivo), c).unwrap();
            fs::write(p.join(lista), "").unwrap();
        }
        let mut listas = HashMap::new();
        for (nome, quem, chave, mais) in [
            ("boa", "ac", "ac", ""),
            ("velha", "ac", "ac", "-crl_lastupdate 20200101000000Z -crl_nextupdate 20200108000000Z"),
            // O nome é o da autoridade, e a chave não.
            ("falsa", "ac_falsa", "pessoa", ""),
            ("da_cancelada", "ac_cancelada", "pessoa", ""),
            ("da_sem_lista", "ac_sem_lista", "pessoa", ""),
            ("revogada", "ac", "ac", ""),
            ("da_raiz", "raiz", "raiz", ""),
        ] {
            let de = if quem == "raiz" { "raiz" } else { "l" };
            let com = format!("ca -config {de}.cnf -keyfile {chave}.key -cert {quem}.pem");
            for (lista, cancela) in [("revogada", "n_revogado"), ("da_raiz", "ac_cancelada")] {
                if nome == lista {
                    openssl(p, &format!("{com} -revoke {cancela}.pem"));
                }
            }
            openssl(p, &format!("{com} -gencrl {mais} -out {nome}.lista"));
            openssl(p, &format!("crl -in {nome}.lista -outform DER -out {nome}.crl"));
            listas.insert(format!("/{nome}.crl"), fs::read(p.join(format!("{nome}.crl"))).unwrap());
        }
        publica(porta, listas);
        DaNuvem { chave_pem: fs::read_to_string(p.join("pessoa.key")).unwrap(), certificados }
    };
    let c = Cadeia {
        nuvem,
        raiz_pem: fs::read_to_string(p.join("raiz.pem")).unwrap(),
        pessoa: pfx("pessoa", "pessoa", ""),
        pessoa_antigo: pfx("pessoa", "antigo", "-legacy"),
        pessoa_4096: pfx("p4096", "p4096", ""),
        empresa: pfx("empresa", "empresa", ""),
        vencido: pfx("vencido", "vencido", ""),
        de_fora: pfx("fora1", "fora1", ""),
        curva: pfx("curva", "curva", ""),
        nao_assinam: ["so_cifra", "ca_que_assina", "estranha"].map(|n| pfx(n, n, "")).into(),
        // A falsa não vai junto: quem confere acha a certa pelo nome, e a conta não fecha.
        mal_emitidos: vec![
            pfx("por_ac_falsa", "por_ac_falsa", ""),
            com("por_ac_vencida", "ac_vencida"),
            com("por_pessoa", "pessoa"),
        ],
    };
    fs::remove_dir_all(&pasta).unwrap();
    c
}

/// A mesma para o processo todo, já aceita como raiz.
pub fn cadeia() -> &'static Cadeia {
    static C: OnceLock<Cadeia> = OnceLock::new();
    C.get_or_init(|| {
        let c = faz();
        crate::aceita_raiz_de_teste(&c.raiz_pem);
        c
    })
}
