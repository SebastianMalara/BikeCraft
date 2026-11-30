"""Release evidence links must work outside the original workstation."""
from pathlib import Path
import re

import pytest


DOCS = Path(__file__).resolve().parents[1] / 'docs/verification'
PRIVATE_TARGET = r'(?:file://)?/Users/|(?:https?://|//)?(?:127\.0\.0\.1|localhost)(?=[:/)>\s])'
PRIVATE_LINK = re.compile(
    rf'(?:\]\(\s*<?|^\s*\[[^\]\n]+\]:\s*<?|<)({PRIVATE_TARGET})',
    re.MULTILINE | re.IGNORECASE,
)
BARE_PREVIEW = re.compile(r'https?://(?:127\.0\.0\.1|localhost)(?=[:/\s]|$)')
CODE = re.compile(r'^```[^\n]*\n.*?^```[^\n]*|\x60[^`\n]+\x60', re.MULTILINE | re.DOTALL)


def has_private_link(markdown):
    return PRIVATE_LINK.search(markdown) is not None or BARE_PREVIEW.search(CODE.sub('', markdown)) is not None


def test_verification_docs_have_no_private_evidence_links():
    offending = [str(path.relative_to(DOCS)) for path in sorted(DOCS.rglob('*.md'))
                 if has_private_link(path.read_text(encoding='utf-8'))]
    assert not offending, f'Private evidence links in {", ".join(offending)}'


@pytest.mark.parametrize(('markdown', 'private'), [
    ('[log](/Users/example/log.txt)', True),
    ('[log](<file:///Users/example/space here.log>)', True),
    ('![preview][capture]\n\n[capture]: /Users/example/capture.png', True),
    ('[preview](http://127.0.0.1:1234/)', True),
    ('<http://127.0.0.1:1234/>', True),
    ('Open http://127.0.0.1:1234/ in the browser.', True),
    ('[runner](../../scripts/release_selfhost.py)', False),
    ('The command used `curl http://127.0.0.1:1234/` during testing.', False),
])
def test_verify_private_link_forms(markdown, private):
    assert has_private_link(markdown) == private
