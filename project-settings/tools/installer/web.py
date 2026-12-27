"""Requests to a program on this PC, over HTTP or over TLS with the one certificate it is known to have.

Task: ask a program on this PC over HTTP
Used by: module

The certificate is compared whole with the file on this PC before anything is sent. So a request goes only to
the program that has this certificate, also where nobody signed it or it names another host.
"""
import http.client
import ssl
from collections import namedtuple
from urllib.parse import urlsplit

from .outcome import Unreachable

Answer = namedtuple("Answer", "status headers body")     # headers: the names in small letters


class Site:
    def __init__(self, url, certificate=None):
        """`certificate`: the PEM file of the program's certificate, for an https url."""
        self.url, self.parts, self.certificate = url, urlsplit(url), certificate

    def _connection(self, timeout):
        host, port = self.parts.hostname, self.parts.port
        if self.parts.scheme == "http" and host in ("127.0.0.1", "::1", "localhost"):
            return http.client.HTTPConnection(host, port, timeout=timeout)
        if self.parts.scheme != "https" or not self.certificate:
            raise Unreachable(f"{self.url} is neither on this PC nor known by its certificate")
        context = ssl.create_default_context()
        context.check_hostname, context.verify_mode = False, ssl.CERT_NONE     # compared whole in `ask`
        return http.client.HTTPSConnection(host, port, timeout=timeout, context=context)

    def ask(self, method, path, body=None, headers=None, timeout=10):
        """The Answer; Unreachable where none comes within `timeout` seconds of silence."""
        connection = None
        try:
            connection = self._connection(timeout)
            connection.connect()
            if self.parts.scheme == "https":
                pem = self.certificate.read_text(encoding="ascii")
                first = pem[pem.index(ssl.PEM_HEADER):pem.index(ssl.PEM_FOOTER) + len(ssl.PEM_FOOTER)]
                if connection.sock.getpeercert(binary_form=True) != ssl.PEM_cert_to_DER_cert(first):
                    raise Unreachable(f"{self.url} has another certificate")
            connection.request(method, path, body=body, headers=headers or {})
            answer = connection.getresponse()
            # A header given twice, as Set-Cookie can be, stands in a list of its own.
            given = {}
            for name, value in answer.getheaders():
                given.setdefault(name.lower(), []).append(value)
            return Answer(answer.status, given, answer.read())
        except (OSError, ValueError, http.client.HTTPException) as e:
            raise Unreachable(f"{self.url} does not answer: {e or type(e).__name__}") from e
        finally:
            if connection is not None:
                connection.close()
