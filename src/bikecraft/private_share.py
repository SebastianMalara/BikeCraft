"""Interoperable authenticated encryption for offline BikeCraft project sharing."""

import base64
import binascii
from contextlib import ExitStack
import json
import os
from pathlib import Path
import re
import secrets

from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

from .diagnostics import PublicInputError
from . import native_runtime

HEADER = b'BikeCraft share v1\n'
MAX_PROJECT_BYTES = 512_000
NONCE_BYTES = 12
TAG_BYTES = 16
MAX_SHARE_BYTES = len(HEADER) + NONCE_BYTES + TAG_BYTES + MAX_PROJECT_BYTES
KEY_BYTES = 32
_KEY = re.compile(r'[A-Za-z0-9_-]{43}')


def _key_text(key: bytes) -> str:
    return base64.urlsafe_b64encode(key).rstrip(b'=').decode('ascii')


def _decode_key(text: str) -> bytes:
    cleaned = text.strip() if len(text) <= 64 else ''
    if not _KEY.fullmatch(cleaned):
        raise PublicInputError('La chiave deve contenere 43 caratteri base64url.')
    key = base64.urlsafe_b64decode(cleaned + '=')
    if _key_text(key) != cleaned:
        raise PublicInputError('La chiave di condivisione non è valida.')
    return key


def _project_bytes(document: dict) -> bytes:
    raw = json.dumps(document, ensure_ascii=False, separators=(',', ':'),
                     allow_nan=False).encode('utf-8')
    if len(raw) > MAX_PROJECT_BYTES:
        raise PublicInputError('Il progetto supera il limite di 512 kB per la condivisione.')
    return raw


def _normalize(document: dict) -> dict:
    if not isinstance(document, dict):
        raise PublicInputError('Il progetto deve essere un oggetto JSON.')
    return native_runtime.run('document.normalize', {'document': document})['document']


def export_share(document: dict) -> tuple[bytes, str]:
    """Encrypt a normalized snapshot and return the file and its separate key."""
    _project_bytes(document)
    payload = _project_bytes(_normalize(document))
    key = secrets.token_bytes(KEY_BYTES)
    nonce = secrets.token_bytes(NONCE_BYTES)
    sealed = AESGCM(key).encrypt(nonce, payload, HEADER)
    return HEADER + nonce + sealed, _key_text(key)


def open_share(raw: bytes, key: str) -> dict:
    """Authenticate the whole envelope before interpreting or normalizing its contents."""
    data_offset = len(HEADER) + NONCE_BYTES
    if (not raw.startswith(HEADER)
            or not data_offset + TAG_BYTES < len(raw) <= MAX_SHARE_BYTES):
        raise PublicInputError('Il file di condivisione non è valido o supera il limite.')
    decoded_key = _decode_key(key)
    try:
        payload = AESGCM(decoded_key).decrypt(raw[len(HEADER):data_offset],
                                              raw[data_offset:], HEADER)
    except InvalidTag as exc:
        raise PublicInputError('Chiave errata o file di condivisione alterato.') from exc
    try:
        document = json.loads(payload.decode('utf-8'))
    except (ValueError, RecursionError) as exc:
        raise PublicInputError('Il contenuto autenticato non è un progetto JSON valido.') from exc
    try:
        return _normalize(document)
    except RecursionError as exc:
        raise PublicInputError('Il contenuto autenticato non è un progetto JSON valido.') from exc


def open_share_base64(encoded: str, key: str) -> dict:
    if len(encoded) > 4 * ((MAX_SHARE_BYTES + 2) // 3):
        raise PublicInputError('Il file di condivisione supera il limite.')
    try:
        raw = base64.b64decode(encoded, validate=True)
    except (binascii.Error, ValueError) as exc:
        raise PublicInputError('Usa un file di condivisione codificato in Base64.') from exc
    return open_share(raw, key)


def write_share(document: dict, destination: Path, key_file: Path) -> None:
    """Create two private files exclusively. Existing paths are never overwritten."""
    if destination.resolve() == key_file.resolve():
        raise PublicInputError('Usa due percorsi distinti per il file e la chiave.')
    envelope, key = export_share(document)
    with ExitStack() as cleanup:
        _write_exclusive(key_file, (key + '\n').encode('ascii'), cleanup)
        _write_exclusive(destination, envelope, cleanup)
        cleanup.pop_all()


def write_opened_project(document: dict, destination: Path) -> None:
    with ExitStack() as cleanup:
        _write_exclusive(destination, _project_bytes(document) + b'\n', cleanup)
        cleanup.pop_all()


def _write_exclusive(path: Path, data: bytes, cleanup: ExitStack) -> None:
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, 'O_BINARY', 0)
    fd = os.open(path, flags, 0o600)
    cleanup.callback(path.unlink, missing_ok=True)
    with os.fdopen(fd, 'wb') as stream:
        stream.write(data)
