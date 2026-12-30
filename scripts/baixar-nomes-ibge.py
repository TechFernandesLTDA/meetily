#!/usr/bin/env python3
"""Baixa os 20.000 nomes e 3.000 sobrenomes mais comuns do IBGE (Censo 2022).

Uso:
    python3 scripts/baixar-nomes-ibge.py

Grava arquivos TSV (`nome<TAB>frequencia`) em:
    frontend/src-tauri/src/speakers/data/ibge_nomes.tsv
    frontend/src-tauri/src/speakers/data/ibge_sobrenomes.tsv

O app não chama o IBGE em tempo de execução: os arquivos são embutidos no binário.
"""

from __future__ import annotations

import concurrent.futures
import json
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

BASE_URL = "https://servicodados.ibge.gov.br/api/v3/nomes/2022/localidade/0/ranking"
MAX_WORKERS = 6
MAX_RETRIES = 4
TIMEOUT_SECONDS = 30

OUT_DIR = Path(__file__).resolve().parent.parent / "frontend/src-tauri/src/speakers/data"


def fetch_page(kind: str, page: int) -> tuple[int, list[dict]]:
    url = f"{BASE_URL}/{kind}?page={page}"
    last_err: Exception | None = None
    for attempt in range(1, MAX_RETRIES + 1):
        req = urllib.request.Request(
            url,
            headers={
                "User-Agent": "meetily-nomes-ibge-script/1.0 (+https://github.com/TechFernandesLTDA/meetily)"
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=TIMEOUT_SECONDS) as resp:
                data = json.loads(resp.read().decode("utf-8"))
                return page, data.get("items", [])
        except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError, json.JSONDecodeError) as err:
            last_err = err
            if isinstance(err, urllib.error.HTTPError) and err.code not in (429, 500, 502, 503, 504):
                raise
            time.sleep(min(2.0 * attempt, 8.0))
    raise RuntimeError(f"Falha ao baixar {kind} página {page}: {last_err}")


def download_ranking(kind: str, total_pages: int, limit: int) -> list[tuple[str, int]]:
    pages: dict[int, list[dict]] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=MAX_WORKERS) as executor:
        futures = {executor.submit(fetch_page, kind, p): p for p in range(1, total_pages + 1)}
        done = 0
        for future in concurrent.futures.as_completed(futures):
            page, items = future.result()
            pages[page] = items
            done += 1
            if done % 100 == 0 or done == total_pages:
                print(f"[{kind}] {done}/{total_pages} páginas baixadas", file=sys.stderr)

    seen: set[str] = set()
    rows: list[tuple[str, int]] = []
    for p in range(1, total_pages + 1):
        for item in pages.get(p, []):
            raw_name = str(item.get("nome", "")).strip().lower()
            if not raw_name or "\t" in raw_name or "\n" in raw_name:
                continue
            if raw_name in seen:
                continue
            freq = int(item.get("frequencia", 0))
            seen.add(raw_name)
            rows.append((raw_name, freq))
            if len(rows) >= limit:
                return rows
    return rows


def write_tsv(path: Path, rows: list[tuple[str, int]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="\n") as f:
        for name, freq in rows:
            f.write(f"{name}\t{freq}\n")


def main() -> None:
    nomes = download_ranking("nome", total_pages=667, limit=20_000)
    sobrenomes = download_ranking("sobrenome", total_pages=100, limit=3_000)

    nomes_path = OUT_DIR / "ibge_nomes.tsv"
    sobrenomes_path = OUT_DIR / "ibge_sobrenomes.tsv"
    write_tsv(nomes_path, nomes)
    write_tsv(sobrenomes_path, sobrenomes)

    print(
        f"Gravado: {nomes_path} ({len(nomes)} nomes, {nomes_path.stat().st_size} bytes)",
        file=sys.stderr,
    )
    print(
        f"Gravado: {sobrenomes_path} ({len(sobrenomes)} sobrenomes, {sobrenomes_path.stat().st_size} bytes)",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main()
