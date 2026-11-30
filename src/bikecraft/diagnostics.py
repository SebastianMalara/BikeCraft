"""Server diagnostics that keep request credentials out of tracebacks."""
import json
import re
import traceback


class PublicInputError(ValueError):
    """A deliberately public validation message."""


def redact(text, secrets):
    text = re.sub(r"(?<=/download/)[A-Za-z0-9_-]{24,}(?=/)", "[redacted]", text)
    variants = {variant for secret in secrets if secret
                for variant in (secret, repr(secret)[1:-1], json.dumps(secret)[1:-1])}
    if not variants:
        return text
    pattern = "|".join(map(re.escape, sorted(variants, key=len, reverse=True)))
    return re.sub(pattern, "[redacted]", text)


def log_failure(logger, operation, exc, *, secrets=None):
    if secrets is None:
        # MCP and CAD workers can receive sensitive data inside arbitrary
        # tool arguments, documents or backend output. Keep only the frames
        # and type in those processes.
        detail = ("Traceback (most recent call last):\n"
                  + "".join(traceback.format_tb(exc.__traceback__))
                  + type(exc).__name__)
    else:
        detail = redact("".join(traceback.format_exception(exc)), secrets)
    logger.error("%s failed\n%s", operation, detail.rstrip())
