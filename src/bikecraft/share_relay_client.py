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

from .diagnostics import PublicInputError
from .private_share import HEADER, MAX_SHARE_BYTES, NONCE_BYTES, TAG_BYTES, _decode_key

_RESOURCE = re.compile(r'/v1/shares/[0-9a-f]{32}')
_PUBLIC_RESOURCE = re.compile(r'/v1/public/[0-9a-f]{32}')
_ID = re.compile(r'[0-9a-f]{32}')


def _token(value: str) -> str:
    if not isinstance(value, str):
        raise PublicInputError('Il token del servizio non è valido.')
    try:
        _decode_key(value)
    except ValueError as exc:
        raise PublicInputError('Il token del servizio non è valido.') from exc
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


def _url(value: str, *, resource: bool, public: bool = False):
    if len(value) > 2048 or any(character.isspace() or ord(character) < 32 or ord(character) == 127
                                for character in value):
        raise PublicInputError('Indirizzo del servizio non valido.')
    try:
        target = urlsplit(value)
    except ValueError:
        raise PublicInputError('Indirizzo del servizio non valido.') from None
    try:
        port = target.port
    except ValueError as exc:
        raise PublicInputError('Porta del servizio non valida.') from exc
    valid_path = (_PUBLIC_RESOURCE if public else _RESOURCE).fullmatch(target.path) if resource else target.path in ('', '/')
    if (not target.hostname or target.username is not None or target.password is not None
            or '?' in value or '#' in value or not valid_path or port == 0):
        raise PublicInputError('Usa un indirizzo del servizio senza credenziali, query o frammenti.')
    if target.scheme == 'http':
        try:
            local = ip_address(target.hostname).is_loopback
        except ValueError:
            local = False
        if local:
            return target
    if target.scheme != 'https':
        raise PublicInputError('Per un servizio remoto usa HTTPS. HTTP è ammesso solo su un IP di loopback.')
    return target


def _request(target, method, path, token, status, *, data=None, extra=None, limit=0, content_type=None):
    connector = HTTPSConnection if target.scheme == 'https' else HTTPConnection
    connection = connector(target.hostname, target.port, timeout=20)
    headers = {**({'Authorization': 'Bearer ' + token} if token is not None else {}), **(extra or {})}
    try:
        # http.client issues one request and never follows redirects.
        connection.request(method, path, body=data, headers=headers)
        response = connection.getresponse()
        if response.status != status:
            raise PublicInputError(f'Il servizio di condivisione ha restituito HTTP {response.status}.')
        if content_type and response.headers.get_content_type() != content_type:
            raise PublicInputError('Il servizio ha restituito un tipo di contenuto inatteso.')
        declared_length = response.length
        if declared_length is not None and declared_length > limit:
            raise PublicInputError('La risposta del servizio supera il limite.')
        result = response.read(limit + 1)
        if declared_length is not None and len(result) < declared_length:
            raise PublicInputError('La risposta del servizio è incompleta.')
        if len(result) > limit:
            raise PublicInputError('La risposta del servizio supera il limite.')
        return result
    except (OSError, HTTPException) as exc:
        raise PublicInputError('Il servizio di condivisione non risponde correttamente.') from exc
    finally:
        connection.close()


def _envelope(raw: bytes) -> bytes:
    if (not raw.startswith(HEADER)
            or not len(HEADER) + NONCE_BYTES + TAG_BYTES < len(raw) <= MAX_SHARE_BYTES):
        raise PublicInputError('Il file deve essere una copia cifrata BikeCraft entro il limite.')
    return raw


def publish_share(origin: str, source: Path, owner_file: Path, token_file: Path,
                  ttl: int = 86400) -> dict:
    target = _url(origin, resource=False)
    if not 60 <= ttl <= 604800:
        raise PublicInputError('La durata deve essere compresa fra 60 e 604800 secondi.')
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
                raise PublicInputError('Il servizio ha restituito un ID non valido.')
            resource_path = '/v1/shares/' + record['id']
            try:
                if (not isinstance(record.get('read_token'), str)
                        or type(record.get('expires_at')) is not int or record['expires_at'] <= 0):
                    raise PublicInputError('Il servizio ha restituito dati di condivisione non validi.')
                token_stream.write((_token(record['read_token']) + '\n').encode('ascii'))
                token_stream.flush()
            except (OSError, ValueError) as exc:
                try:
                    _request(target, 'DELETE', resource_path, owner, 204)
                except ValueError:
                    raise PublicInputError('Impossibile salvare il token o revocare la risorsa. '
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


def index_share(url: str, owner_file: Path, title: str) -> None:
    """Explicitly disclose a title in the optional shared archive."""
    target = _url(url, resource=True)
    if (not isinstance(title, str) or not title.strip() or len(title) > 120
            or any(ord(c) < 32 or ord(c) == 127 or 0xD800 <= ord(c) <= 0xDFFF for c in title)):
        raise PublicInputError('Il titolo deve contenere da 1 a 120 caratteri stampabili.')
    body = json.dumps({'title':title}, ensure_ascii=False, separators=(',', ':')).encode('utf-8')
    _request(target, 'POST', '/v1/archive/' + target.path.rsplit('/',1)[1], read_token(owner_file),
             204, data=body, extra={'Content-Type':'application/json'})


def unindex_share(url: str, owner_file: Path) -> None:
    """Remove the title and archive-wide access, retaining individual share access."""
    target = _url(url, resource=True)
    _request(target, 'DELETE', '/v1/archive/' + target.path.rsplit('/',1)[1], read_token(owner_file), 204)


def search_shared_archive(origin: str, token_file: Path, query: str = '') -> dict:
    """Search explicitly indexed public-to-archive metadata without decrypting projects."""
    return search_shared_archive_with_token(origin, read_token(token_file), query)


def search_shared_archive_with_token(origin: str, token: str, query: str = '') -> dict:
    target = _url(origin, resource=False)
    if not isinstance(query, str) or len(query) > 120 or any(ord(c) < 32 or ord(c) == 127 for c in query):
        raise PublicInputError('Ricerca non valida.')
    raw = _request(target, 'GET', '/v1/archive', _token(token), 200,
                   limit=1024 * 1024, content_type='application/json')
    try:
        value = json.loads(raw)
        rows = value['shares']
        if not isinstance(rows, list) or len(rows) > 1000:
            raise ValueError
        for row in rows:
            if (not isinstance(row, dict) or set(row) != {'id','title','expires_at'}
                    or not isinstance(row['id'],str) or not _ID.fullmatch(row['id'])
                    or not isinstance(row['title'],str) or not row['title'].strip()
                    or len(row['title']) > 120 or any(ord(c) < 32 or ord(c) == 127 for c in row['title'])
                    or type(row['expires_at']) is not int or row['expires_at'] <= 0):
                raise ValueError
        needle = query.casefold()
        return {'shares':[{'url':target._replace(path='/v1/shares/'+row['id']).geturl(),
                           'title':row['title'],'expires_at':row['expires_at']}
                          for row in rows if needle in row['title'].casefold()]}
    except (TypeError, KeyError, ValueError, UnicodeError) as exc:
        raise PublicInputError('Il servizio ha restituito un archivio non valido.') from exc


def fetch_archive_bytes(origin: str, share_id: str, token: str) -> bytes:
    """Fetch only a selected ID on the launch-configured origin."""
    target = _url(origin, resource=False)
    if not isinstance(share_id, str) or not _ID.fullmatch(share_id):
        raise PublicInputError('ID della copia non valido.')
    data = _request(target, 'GET', '/v1/shares/' + share_id, _token(token), 200,
                    limit=MAX_SHARE_BYTES, content_type='application/octet-stream')
    return _envelope(data)


def grant_share(url: str, owner_file: Path, token_file: Path) -> dict:
    """Create one separately revocable read credential for an existing share."""
    target = _url(url, resource=True)
    owner = read_token(owner_file)
    collection = target.path + '/grants'
    with ExitStack() as cleanup:
        stream = _create_private(token_file, cleanup)
        record = None
        try:
            with stream:
                raw = _request(target, 'POST', collection, owner, 201, data=b'',
                               limit=4096, content_type='application/json')
                record = json.loads(raw)
                if not isinstance(record,dict) or not isinstance(record.get('id'),str) or not _ID.fullmatch(record['id']):
                    raise PublicInputError('Il servizio ha restituito un ID di permesso non valido.')
                if (not isinstance(record.get('read_token'),str)
                        or type(record.get('expires_at')) is not int or record['expires_at'] <= 0):
                    raise PublicInputError('Il servizio ha restituito un permesso non valido.')
                stream.write((_token(record['read_token'])+'\n').encode('ascii'))
                stream.flush()
        except (OSError,ValueError) as exc:
            if isinstance(record,dict) and isinstance(record.get('id'),str) and _ID.fullmatch(record['id']):
                try:
                    _request(target,'DELETE',collection+'/'+record['id'],owner,204)
                except ValueError:
                    raise PublicInputError('Impossibile salvare o revocare il permesso. '
                                     f'Il permesso ha ID {record["id"]}.') from exc
            raise
        cleanup.pop_all()
    return {'grant_id':record['id'],'expires_at':record['expires_at']}


def list_share_grants(url: str, owner_file: Path) -> dict:
    target = _url(url, resource=True)
    raw = _request(target,'GET',target.path+'/grants',read_token(owner_file),200,
                   limit=8192,content_type='application/json')
    try:
        value=json.loads(raw); grants=value['grants']
        if not isinstance(grants,list) or len(grants)>32:
            raise ValueError
        for grant in grants:
            if (not isinstance(grant,dict) or set(grant)!={'id','created_at','expires_at'}
                    or not isinstance(grant['id'],str) or not _ID.fullmatch(grant['id'])
                    or type(grant['created_at']) is not int or type(grant['expires_at']) is not int
                    or grant['created_at'] <= 0 or grant['expires_at'] <= 0):
                raise ValueError
        return {'grants':grants}
    except (TypeError,KeyError,ValueError,UnicodeError) as exc:
        raise PublicInputError('Il servizio ha restituito permessi non validi.') from exc


def revoke_share_grant(url: str, owner_file: Path, grant_id: str) -> None:
    target=_url(url,resource=True)
    if not isinstance(grant_id,str) or not _ID.fullmatch(grant_id):
        raise PublicInputError('ID del permesso non valido.')
    _request(target,'DELETE',target.path+'/grants/'+grant_id,read_token(owner_file),204)


def publish_public_project(origin: str, project_file: Path, owner_file: Path, title: str, confirm: bool) -> dict:
    """Publish a separate plaintext project snapshot after explicit confirmation."""
    from .private_share import MAX_PROJECT_BYTES
    if confirm is not True:
        raise PublicInputError('La pubblicazione richiede conferma esplicita.')
    with project_file.open('rb') as stream:
        source=stream.read(MAX_PROJECT_BYTES+1)
    if len(source)>MAX_PROJECT_BYTES:
        raise PublicInputError('Il progetto supera il limite di 512 kB.')
    try:
        document=json.loads(source)
    except (ValueError,UnicodeError,RecursionError) as exc:
        raise PublicInputError('Il progetto JSON non è valido.') from exc
    return publish_public_document(origin,document,read_token(owner_file),title,confirm)


def publish_public_document(origin: str, document: dict, owner_token: str, title: str, confirm: bool, require_exact: bool = False) -> dict:
    """Publish an explicit snapshot using an in-memory owner credential."""
    from .private_share import _project_bytes
    if confirm is not True:
        raise PublicInputError('La pubblicazione richiede conferma esplicita.')
    if (not isinstance(title,str) or not title.strip() or len(title)>120
            or any(ord(c)<32 or ord(c)==127 or 0xD800<=ord(c)<=0xDFFF for c in title)):
        raise PublicInputError('Il titolo deve contenere da 1 a 120 caratteri stampabili.')
    try:
        if not isinstance(document,dict): raise ValueError
        _project_bytes(document)
        payload={'confirm':True,'title':title,'document':document}
        if require_exact is True: payload['require_exact']=True
        body=json.dumps(payload,ensure_ascii=False,separators=(',', ':'),allow_nan=False).encode('utf-8')
    except (ValueError,TypeError,UnicodeError,RecursionError) as exc:
        raise PublicInputError('Il progetto JSON non è valido.') from exc
    target=_url(origin,resource=False)
    raw=_request(target,'POST','/v1/public',_token(owner_token),201,data=body,
                 extra={'Content-Type':'application/json'},limit=4096,content_type='application/json')
    result=_public_row(json.loads(raw))
    result['url']=target._replace(path='/v1/public/'+result.pop('id')).geturl()
    return result


def _public_row(row):
    if (not isinstance(row,dict) or set(row)!={'id','title','created_at','sha256','bytes'}
            or not isinstance(row['id'],str) or not _ID.fullmatch(row['id'])
            or not isinstance(row['title'],str) or not row['title'].strip() or len(row['title'])>120
            or any(ord(c)<32 or ord(c)==127 or 0xD800<=ord(c)<=0xDFFF for c in row['title'])
            or type(row['created_at']) is not int or row['created_at']<=0
            or not isinstance(row['sha256'],str) or not re.fullmatch('[0-9a-f]{64}',row['sha256'])
            or type(row['bytes']) is not int or not 0<row['bytes']<=512000):
        raise PublicInputError('Il servizio ha restituito metadati pubblici non validi.')
    return dict(row)


def list_public_projects(origin: str, query: str = '') -> dict:
    target=_url(origin,resource=False)
    if not isinstance(query,str) or len(query)>120 or any(ord(c)<32 or ord(c)==127 for c in query):
        raise PublicInputError('Ricerca non valida.')
    raw=_request(target,'GET','/v1/public',None,200,limit=128000,content_type='application/json')
    try:
        rows=json.loads(raw)['snapshots']
        if not isinstance(rows,list) or len(rows)>100:
            raise ValueError
        result=[]
        for entry in rows:
            row=_public_row(entry)
            if query.casefold() in row['title'].casefold():
                row['url']=target._replace(path='/v1/public/'+row.pop('id')).geturl()
                result.append(row)
        return {'snapshots':result}
    except (KeyError,TypeError,ValueError,UnicodeError) as exc:
        raise PublicInputError('Il servizio ha restituito un archivio pubblico non valido.') from exc


def open_public_project(url: str, destination: Path) -> None:
    from .private_share import MAX_PROJECT_BYTES, _normalize
    target=_url(url,resource=True,public=True)
    data=_request(target,'GET',target.path,None,200,limit=MAX_PROJECT_BYTES,content_type='application/json')
    try:
        document=json.loads(data)
        if not isinstance(document,dict): raise ValueError
        _normalize(document)
    except (ValueError,TypeError,UnicodeError,RecursionError) as exc:
        raise PublicInputError('Il progetto pubblico non è valido.') from exc
    _save_private(destination,data)


def unpublish_public_project(url: str, owner_file: Path) -> None:
    target=_url(url,resource=True,public=True)
    _request(target,'DELETE',target.path,read_token(owner_file),204)


def fetch_public_bytes(origin: str, snapshot_id: str) -> bytes:
    """Fetch a public snapshot only from the operator-configured origin."""
    from .private_share import MAX_PROJECT_BYTES, _normalize
    target=_url(origin,resource=False)
    if not isinstance(snapshot_id,str) or not _ID.fullmatch(snapshot_id):
        raise PublicInputError('ID pubblico non valido.')
    raw=_request(target,'GET','/v1/public/'+snapshot_id,None,200,
                 limit=MAX_PROJECT_BYTES,content_type='application/json')
    try:
        document=json.loads(raw)
        if not isinstance(document,dict): raise ValueError
        _normalize(document)
    except (ValueError,TypeError,UnicodeError,RecursionError) as exc:
        raise PublicInputError('Il progetto pubblico non è valido.') from exc
    return raw


def unpublish_public_id(origin: str, snapshot_id: str, owner_token: str) -> None:
    """Unpublish an ID only on the operator-configured relay."""
    target=_url(origin,resource=False)
    if not isinstance(snapshot_id,str) or not _ID.fullmatch(snapshot_id):
        raise PublicInputError('ID pubblico non valido.')
    _request(target,'DELETE','/v1/public/'+snapshot_id,_token(owner_token),204)
