"""Monta a cadeia da ICP-Brasil que o programa leva: raízes v5 e v12 e tudo que elas assinaram e ainda vale.
Uso: python3 -I cadeia.py pasta-com-os-crt pasta-de-saida"""
import sys, os, datetime
from cryptography import x509
from cryptography.hazmat.primitives.serialization import Encoding
from cryptography.hazmat.primitives.asymmetric import padding
de, para = sys.argv[1:3]
agora = datetime.datetime.now(datetime.timezone.utc)
todos = [x509.load_pem_x509_certificate(open(os.path.join(de, f), 'rb').read()) for f in sorted(os.listdir(de))]
nome = lambda c: c.subject.get_attributes_for_oid(x509.NameOID.COMMON_NAME)[0].value
raizes = [c for c in todos if c.subject == c.issuer and nome(c).endswith((' v5', ' v12'))]
bons, fila = [], list(raizes)
while fila:
    pai = fila.pop(0)
    for c in todos:
        if c.issuer != pai.subject or c in bons or c in raizes or c.not_valid_after_utc < agora: continue
        try: pai.public_key().verify(c.signature, c.tbs_certificate_bytes, padding.PKCS1v15(), c.signature_hash_algorithm)
        except Exception: continue
        bons.append(c); fila.append(c)
def grava(arq, l):
    with open(os.path.join(para, arq), 'w') as f:
        for c in sorted(l, key=lambda c: (nome(c), c.serial_number)):
            f.write(f"# {nome(c)}, até {c.not_valid_after_utc:%d/%m/%Y}\n" + c.public_bytes(Encoding.PEM).decode())
    print(arq, len(l), os.path.getsize(os.path.join(para, arq)))
grava('raizes.pem', raizes); grava('intermediarias.pem', bons)
