"""Explicit client for an encrypted-project relay. Credentials stay in headers."""

from contextlib import ExitStack
from http.client import HTTPConnection, HTTPSConnection, HTTPException
from ipaddress import ip_address
import json
import os
from pathlib import Path
import re
import secrets
from urllib.parse import urlsplit

from .private_share import HEADER, MAX_SHARE_BYTES, NONCE_BYTES, TAG_BYTES, _decode_key

_RESOURCE = re.compile(r'/v1/shares/[0-9a-f]{32}')
_ID = re.compile(r'[0-9a-f]{32}')


def _token(value: str) -> str:
    try:
        _decode_key(value)
    except ValueError as exc:
        raise ValueError('Il token del servizio non è valido.') from exc
    return value.strip()


def read_token(path: Path) -> str:
    with path.open(encoding='ascii') as stream:
        return _token(stream.read(65))


def _create_private(path: Path, cleanup: ExitStack):
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, 'O_BINARY', 0)
    fd = os.open(path, flags, 0o600)
    cleanup.callback(path.unlink, missing_ok=True)
    return os.fdopen(fd, 'wb')


def _save_private(path: Path, contents: bytes) -> None:
    with ExitStack() as cleanup:
        with _create_private(path, cleanup) as stream:
            stream.write(contents)
        cleanup.pop_all()


def generate_token(path: Path) -> None:
    _save_private(path, (secrets.token_urlsafe(32) + '\n').encode('ascii'))


def _url(value: str, *, resource: bool):
    if len(value) > 2048 or any(character.isspace() or ord(character) < 32 or ord(character) == 127
                                for character in value):
        raise ValueError('Indirizzo del servizio non valido.')
    target = urlsplit(value)
    try:
        port = target.port
    except ValueError as exc:
        raise ValueError('Porta del servizio non valida.') from exc
    valid_path = _RESOURCE.fullmatch(target.path) if resource else target.path in ('', '/')
    if (not target.hostname or target.username is not None or target.password is not None
            or '?' in value or '#' in value or not valid_path or port == 0):
        raise ValueError('Usa un indirizzo del servizio senza credenziali, query o frammenti.')
    if target.scheme == 'http':
        try:
            local = ip_address(target.hostname).is_loopback
        except ValueError:
            local = False
        if local:
            return target
    if target.scheme != 'https':
        raise ValueError('Per un servizio remoto usa HTTPS. HTTP è ammesso solo su un IP di loopback.')
    return target


def _request(target, method, path, token, status, *, data=None, extra=None, limit=0, content_type=None):
    connector = HTTPSConnection if target.scheme == 'https' else HTTPConnection
    connection = connector(target.hostname, target.port, timeout=20)
    headers = {'Authorization': 'Bearer ' + token, **(extra or {})}
    try:
        # http.client issues one request and never follows redirects.
        connection.request(method, path, body=data, headers=headers)
        response = connection.getresponse()
        if response.status != status:
            raise ValueError(f'Il servizio di condivisione ha restituito HTTP {response.status}.')
        if content_type and response.headers.get_content_type() != content_type:
            raise ValueError('Il servizio ha restituito un tipo di contenuto inatteso.')
        declared_length = response.length
        if declared_length is not None and declared_length > limit:
            raise ValueError('La risposta del servizio supera il limite.')
        result = response.read(limit + 1)
        if declared_length is not None and len(result) < declared_length:
            raise ValueError('La risposta del servizio è incompleta.')
        if len(result) > limit:
            raise ValueError('La risposta del servizio supera il limite.')
        return result
    except (OSError, HTTPException) as exc:
        raise ValueError('Il servizio di condivisione non risponde correttamente.') from exc
    finally:
        connection.close()


def _envelope(raw: bytes) -> bytes:
    if (not raw.startswith(HEADER)
            or not len(HEADER) + NONCE_BYTES + TAG_BYTES < len(raw) <= MAX_SHARE_BYTES):
        raise ValueError('Il file deve essere una copia cifrata BikeCraft entro il limite.')
    return raw


def publish_share(origin: str, source: Path, owner_file: Path, token_file: Path,
                  ttl: int = 86400) -> dict:
    target = _url(origin, resource=False)
    if not 60 <= ttl <= 604800:
        raise ValueError('La durata deve essere compresa fra 60 e 604800 secondi.')
    with source.open('rb') as stream:
        data = _envelope(stream.read(MAX_SHARE_BYTES + 1))
    owner = read_token(owner_file)
    with ExitStack() as cleanup:
        with _create_private(token_file, cleanup) as token_stream:
            raw = _request(target, 'POST', '/v1/shares', owner, 201, data=data,
                           extra={'Content-Type': 'application/octet-stream', 'X-BikeCraft-TTL': str(ttl)},
                           limit=4096, content_type='application/json')
            record = json.loads(raw)
            if (not isinstance(record, dict) or not isinstance(record.get('id'), str)
                    or not _ID.fullmatch(record['id'])):
                raise ValueError('Il servizio ha restituito un ID non valido.')
            resource_path = '/v1/shares/' + record['id']
            try:
                if (not isinstance(record.get('read_token'), str)
                        or type(record.get('expires_at')) is not int or record['expires_at'] <= 0):
                    raise ValueError('Il servizio ha restituito dati di condivisione non validi.')
                token_stream.write((_token(record['read_token']) + '\n').encode('ascii'))
                token_stream.flush()
            except (OSError, ValueError) as exc:
                try:
                    _request(target, 'DELETE', resource_path, owner, 204)
                except ValueError:
                    raise ValueError('Impossibile salvare il token o revocare la risorsa. '
                                     f'La risorsa ha ID {record["id"]}.') from exc
                raise
        cleanup.pop_all()
    return {'url': target._replace(path=resource_path).geturl(), 'expires_at': record['expires_at']}


def fetch_share(url: str, token_file: Path, destination: Path) -> None:
    target = _url(url, resource=True)
    token = read_token(token_file)
    with ExitStack() as cleanup:
        with _create_private(destination, cleanup) as stream:
            data = _request(target, 'GET', target.path, token, 200,
                            limit=MAX_SHARE_BYTES, content_type='application/octet-stream')
            stream.write(_envelope(data))
        cleanup.pop_all()


def revoke_share(url: str, owner_file: Path) -> None:
    target = _url(url, resource=True)
    _request(target, 'DELETE', target.path, read_token(owner_file), 204)
