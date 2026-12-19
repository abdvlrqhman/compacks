# Security

Compacks runs locally and reads agent transcripts, which can contain secrets. Everything it writes under
`~/.compacks` (packs, checkpoints, pins, the archive, logs) is readable by its owner only. It redacts known secret shapes (API keys,
tokens, JWTs, private keys, passwords in URLs and assignments) before anything is stored in `~/.compacks` or injected
into a session, and makes no network calls except the daily update check against this repository's releases
(checksum-verified; `COMPACKS_NO_UPDATE=1` turns it off).

Found a vulnerability, or a secret shape that slips through? Email **support@spacie.net** rather than opening a public
issue. We reply within a few days.
