"""Local administrator commands. Files and terminal prompts carry credentials."""
from getpass import GetPassWarning, getpass
import os
from pathlib import Path
import secrets
import sqlite3
import sys
import warnings

from .multiuser import MultiUserStore
from .diagnostics import PublicInputError


def add_commands(subparsers):
    parser = subparsers.add_parser('users', help='Administer a multi-user data folder locally')
    commands = parser.add_subparsers(dest='users_command', required=True)
    for name in ('init', 'create', 'reset'):
        command = commands.add_parser(name)
        command.add_argument('username')
        if name == 'create':
            command.add_argument('--admin', action='store_true')
        if name == 'reset':
            command.add_argument('--code-file', required=True, type=Path)
    commands.add_parser('backup').add_argument('destination', type=Path)


def _prompt_password():
    if not sys.stdin.isatty():
        raise PublicInputError('A terminal is required for password entry.')
    with warnings.catch_warnings():
        warnings.simplefilter('error', GetPassWarning)
        try:
            password = getpass('New password: ')
            repeated = getpass('Repeat password: ')
        except (GetPassWarning, EOFError):
            raise PublicInputError('Secure terminal password entry is unavailable.') from None
    if password != repeated:
        raise PublicInputError('Passwords do not match.')
    return password


def _write_reset(store, username, path):
    descriptor = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    try:
        code = secrets.token_hex(32)
        with os.fdopen(descriptor, 'w', encoding='ascii') as stream:
            stream.write(code + '\n')
            stream.flush()
            os.fsync(stream.fileno())
        store.issue_reset(username, code)
    except BaseException:
        path.unlink(missing_ok=True)
        raise


def run(args):
    store = MultiUserStore()
    try:
        if args.users_command == 'init':
            store.initialize(args.username, _prompt_password())
        else:
            store.initialize()
            if args.users_command == 'create':
                store.create_user(args.username, _prompt_password(), admin=args.admin)
            elif args.users_command == 'reset':
                _write_reset(store, args.username, args.code_file)
            elif args.users_command == 'backup':
                store.backup(args.destination)
    except (OSError, sqlite3.Error):
        raise PublicInputError('Unable to access the account database or output file.') from None
