# Security Policy

Please do not report security problems in a public issue. Use GitHub private
vulnerability reporting for this repository, and include steps to reproduce,
the Ompong version, and your operating system.

Fixes are made for the latest release only. Problems in the underlying web
engine (WebView2/Chromium, WebKit, Gecko) belong to its vendor and are fixed
through engine updates; Ompong's job is to ship those updates promptly and to
never weaken engine sandboxing, certificate checks, or extension signature
verification.
