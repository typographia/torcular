#!/usr/bin/env python3
"""Generate the compliant Adobe.PubSec S5 fixture (pubsec_s5_compliant.pdf and
compliant.cms).  Requires the recipient.pem fixture and python-cryptography;
the file key is random, so regenerating changes the fixture bytes."""
import hashlib, os, struct, sys
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
from cryptography import x509

import os
FIX=os.path.join(os.path.dirname(os.path.abspath(__file__)), '..',
                 'crates/torcular-content/tests/fixtures/pubsec') + os.sep
pem=open(FIX+'recipient.pem','rb').read()
key=serialization.load_pem_private_key(pem,password=None)
cert=x509.load_pem_x509_certificate(pem)
pub=key.public_key()

def tlv(tag, content):
    n=len(content)
    if n<128: head=bytes([n])
    else:
        b=n.to_bytes((n.bit_length()+7)//8,'big'); head=bytes([0x80|len(b)])+b
    return bytes([tag])+head+content

def der_int(value):
    b=value.to_bytes(max(1,(value.bit_length()+7)//8),'big')
    if b[0]&0x80: b=b'\x00'+b
    return tlv(0x02,b)

def der_oid(dotted):
    parts=[int(p) for p in dotted.split('.')]
    body=bytes([40*parts[0]+parts[1]])
    for p in parts[2:]:
        chunk=[p&0x7f]; p>>=7
        while p: chunk.append(0x80|(p&0x7f)); p>>=7
        body+=bytes(reversed(chunk))
    return tlv(0x06,body)

def der_seq(*items): return tlv(0x30,b''.join(items))
def der_set(*items): return tlv(0x31,b''.join(items))
def der_octets(data): return tlv(0x04,data)
def der_null(): return b'\x05\x00'

def object_key(file_key, num, gen=0):
    material=file_key+num.to_bytes(3,'little')+gen.to_bytes(2,'little')+b'sAlT'
    return hashlib.md5(material).digest()[:16]

def aes_encrypt(data, k):
    iv=os.urandom(16)
    pad=16-(len(data)%16)
    data=data+bytes([pad])*pad
    enc=Cipher(algorithms.AES(k),modes.CBC(iv)).encryptor()
    return iv+enc.update(data)+enc.finalize()

file_key=os.urandom(16)
content=b'BT /F1 18 Tf 20 40 Td (Hello PubSec) Tj ET'
enc_content=aes_encrypt(content, object_key(file_key,4))

# CMS EnvelopedData wrapping file_key directly
issuer=cert.issuer.public_bytes()
serial=der_int(cert.serial_number)
ias=der_seq(issuer, serial)
rsa_alg=der_seq(der_oid('1.2.840.113549.1.1.1'), der_null())
enc_key=pub.encrypt(file_key, padding.PKCS1v15())
ktri=der_seq(der_int(0), ias, rsa_alg, der_octets(enc_key))
aes_alg=der_seq(der_oid('2.16.840.1.101.3.4.1.2'), der_octets(os.urandom(16)))
eci=der_seq(der_oid('1.2.840.113549.1.7.1'), aes_alg)
env=der_seq(der_int(0), der_set(ktri), eci)
cms=der_seq(der_oid('1.2.840.113549.1.7.3'), tlv(0xa0, env))

def build(encrypted=True):
    objs={}
    objs[1]=b'<</Type/Catalog/Pages 2 0 R>>'
    objs[2]=b'<</Type/Pages/Kids[3 0 R]/Count 1>>'
    objs[3]=b'<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Resources<</Font<</F1 5 0 R>>>>/Contents 4 0 R>>'
    body = enc_content if encrypted else content
    objs[4]=b'<</Length %d>>stream\n' % len(body) + body + b'\nendstream'
    objs[5]=b'<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>'
    recip=b'<'+cms.hex().encode()+b'>'
    if encrypted:
        objs[6]=(b'<</Filter/Adobe.PubSec/SubFilter/adbe.pkcs7.s5/V 4/R 4/Length 128'
             b'/CF<</DefaultCryptFilter<</CFM/AESV2/Length 128/Recipients['+recip+b']>>>>'
             b'/StmF/DefaultCryptFilter/StrF/DefaultCryptFilter/EncryptMetadata true>>')
    out=bytearray(b'%PDF-1.7\n%\xe2\xe3\xcf\xd3\n')
    offsets={}
    for num in sorted(objs):
        offsets[num]=len(out)
        out+=b'%d 0 obj\n' % num + objs[num] + b'\nendobj\n'
    xref=len(out)
    out+=b'xref\n0 7\n0000000000 65535 f \n'
    for num in range(1,7 if encrypted else 6):
        out+=b'%010d 00000 n \n' % offsets[num]
    enc_entry = b'/Encrypt 6 0 R' if encrypted else b''
    size = 7 if encrypted else 6
    out+=b'trailer\n<</Size %d/Root 1 0 R' % size + enc_entry + b'/ID[<'+hashlib.md5(content).hexdigest().encode()+b'><'+hashlib.md5(file_key).hexdigest().encode()+b'>]>>\n'
    out+=b'startxref\n%d\n%%%%EOF\n' % xref
    return bytes(out)

pdf=build()
open(FIX+'pubsec_s5_plain.pdf','wb').write(build(False))
open(FIX+'pubsec_s5_compliant.pdf','wb').write(pdf)
open(FIX+'compliant.cms','wb').write(cms)
print('pdf bytes', len(pdf), 'cms', len(cms), 'key', file_key.hex())