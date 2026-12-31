---
name: verificar
description: Checks Meetily Live Plus (frontend tests, Rust tests and a real recording) before saying a change works. / Confere o app antes de dizer que funciona.
---

# Verify Meetily Live Plus

## 1. Frontend tests (run anywhere with Bun)

```bash
cd frontend
pnpm install --frozen-lockfile
pnpm run test
```

## 2. Native code and the app

Follow the sidecar setup in `docs/BUILDING.md`, then run the Rust tests of the subsystem you changed and `pnpm run tauri:dev` from `frontend/`. Exercise the changed path in the app.

## 3. Audio or transcription changes

Run the recording test in `docs/teste-de-gravacao.md` on a test copy with its own data folder, never on the daily install. No private audio or transcript goes into the repository.

## Before saying it works

Report what ran, the result, the platform and what was not tested. A successful build is not a working app.
