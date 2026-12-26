#!/usr/bin/env python3
"""Gera todos os ícones do Meetily Live Plus a partir de um desenho só.

Identidade "Duas vozes": um "m" feito de dois arcos, a sua voz (branco) e a de
quem participa (pêssego), sobre petróleo. Ver docs/marca/README.md.

Saídas:
  - macOS: icon.icns e app_icon.icns (margem e sombra do padrão da Apple);
  - Windows: icon.ico, app_icon.ico, Square*Logo.png, StoreLogo.png;
  - Linux e janela: os PNG deste diretório;
  - barra de menus do macOS: tray/tray-template.png (imagem template, só alfa);
  - interface: public/ e o favicon.

O selo da barra de tarefas (taskbar/) não faz parte da marca e não muda aqui.

Uso (requer Pillow; o .icns só é refeito no macOS, com iconutil):
    python3 frontend/src-tauri/icons/gerar.py
"""

import io
import math
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

AQUI = Path(__file__).resolve().parent
FRONT = AQUI.parents[1]
PETROLEO = (0x18, 0x5B, 0x62)
BRANCO = (0xFF, 0xFF, 0xFF)
PESSEGO = (0xFF, 0xB0, 0x8F)
TRACO = 13.0  # espessura das vozes, na grade de 100
RAIO = 11.5   # raio dos arcos


def voz(x: float, topo: float) -> list[tuple[float, float]]:
    """Arco que começa em x, na grade de 100. A base das duas vozes é a mesma."""
    passo = 0.12
    esquerda = [(x, 71 - i * passo) for i in range(int((71 - topo) / passo) + 1)]
    arco = [
        (x + RAIO - RAIO * math.cos(math.pi * i / 300), topo - RAIO * math.sin(math.pi * i / 300))
        for i in range(301)
    ]
    direita = [(x + 2 * RAIO, topo + i * passo) for i in range(int((71 - topo) / passo) + 1)]
    return esquerda + arco + direita


SUA = voz(27, 42)
DELES = [p for p in voz(50, 49) if not (p[0] == 50 and p[1] > 49)]


def pintar(d: ImageDraw.ImageDraw, pontos, cor, lado: float, origem: float, ampliar: float) -> None:
    u = lado / 100
    r = TRACO / 2 * u * ampliar
    for x, y in pontos:
        px = origem + (50 + (x - 50) * ampliar) * u
        py = origem + (50 + (y - 50.75) * ampliar) * u
        d.ellipse((px - r, py - r, px + r, py + r), fill=cor)


def glifo(d, lado, origem, ampliar, sua=BRANCO, deles=PESSEGO) -> None:
    pintar(d, DELES, deles, lado, origem, ampliar)
    pintar(d, SUA, sua, lado, origem, ampliar)


def ladrilho(px: int, margem_mac: bool = False) -> Image.Image:
    """Ícone colorido. Com margem_mac, segue a grade de 824/1024 do macOS."""
    s = 8 if px <= 128 else 4 if px <= 512 else 2
    n = px * s
    lado = n * 824 / 1024 if margem_mac else float(n)
    origem = (n - lado) / 2
    forma = Image.new("L", (n, n), 0)
    fd = ImageDraw.Draw(forma)
    if margem_mac:
        # Lados retos e cantos que entram aos poucos na curva, como os da Apple.
        c, exp = 0.285 * lado, 2 / 2.6
        canto = [
            (c * (1 - math.cos(t) ** exp), c * (1 - math.sin(t) ** exp))
            for t in (math.pi / 2 * i / 200 for i in range(201))
        ]
        a, z = origem, origem + lado
        fd.polygon(
            [(a + x, a + y) for x, y in canto]
            + [(z - x, a + y) for x, y in reversed(canto)]
            + [(z - x, z - y) for x, y in canto]
            + [(a + x, z - y) for x, y in reversed(canto)],
            fill=255,
        )
    else:
        fd.rounded_rectangle((0, 0, n - 1, n - 1), radius=0.225 * n, fill=255)

    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    if margem_mac and px >= 64:
        sombra = Image.new("L", (n, n), 0)
        sombra.paste(forma, (0, round(n * 0.010)))
        sombra = sombra.filter(ImageFilter.GaussianBlur(n * 0.012)).point(lambda v: v * 30 // 100)
        img.paste((0, 0, 0, 255), (0, 0), sombra)
        img.putalpha(sombra)
    cor = Image.new("RGBA", (n, n), PETROLEO + (255,))
    # Em 16 a 32 px o "m" cresce para continuar legível.
    glifo(ImageDraw.Draw(cor), lado, origem, 1.22 if px <= 32 else 1.1 if px <= 64 else 1.0)
    cor.putalpha(forma)
    img = Image.alpha_composite(img, cor)
    return img.resize((px, px), Image.LANCZOS)


def template(px: int) -> Image.Image:
    """Glifo da barra de menus: preto com alfa; o macOS pinta na cor da barra."""
    n = px * 16
    mascara = Image.new("L", (n, n), 0)
    glifo(ImageDraw.Draw(mascara), n, 0, 1.42, 255, 255)
    img = Image.new("RGBA", (px, px), (0, 0, 0, 0))
    img.putalpha(mascara.resize((px, px), Image.LANCZOS))
    return img


def salvar(img: Image.Image, *destinos: Path) -> None:
    for destino in destinos:
        img.save(destino, optimize=True)


def ico(tamanhos: list[int]) -> bytes:
    """O Tauri usa a primeira camada em desenvolvimento, por isso 32 vem antes."""
    quadros = []
    for t in tamanhos:
        b = io.BytesIO()
        ladrilho(t).save(b, "PNG", optimize=True)
        quadros.append((t, b.getvalue()))
    saida = struct.pack("<HHH", 0, 1, len(quadros))
    posicao = 6 + 16 * len(quadros)
    for t, dados in quadros:
        saida += struct.pack("<BBBBHHII", t % 256, t % 256, 0, 0, 1, 32, len(dados), posicao)
        posicao += len(dados)
    return saida + b"".join(dados for _, dados in quadros)


def main() -> None:
    for t in (32, 128):
        salvar(ladrilho(t), AQUI / f"{t}x{t}.png")
    salvar(ladrilho(256), AQUI / "128x128@2x.png")
    for t in (16, 32, 128, 256, 512):
        salvar(ladrilho(t), AQUI / f"icon_{t}x{t}.png")
        salvar(ladrilho(2 * t), AQUI / f"icon_{t}x{t}@2x.png")
    salvar(ladrilho(1024), AQUI / "icon.png")
    for t in (30, 44, 71, 89, 107, 142, 150, 284, 310):
        salvar(ladrilho(t), AQUI / f"Square{t}x{t}Logo.png")
    salvar(ladrilho(50), AQUI / "StoreLogo.png")

    dados = ico([32, 16, 24, 48, 64, 256])
    for nome in ("icon.ico", "app_icon.ico"):
        (AQUI / nome).write_bytes(dados)
    (FRONT / "src/app/favicon.ico").write_bytes(ico([32, 16, 48]))

    for t, nome in ((18, "tray-template.png"), (36, "tray-template@2x.png")):
        salvar(template(t), AQUI / "tray" / nome)

    salvar(ladrilho(256), FRONT / "public/icon_128x128.png")
    salvar(ladrilho(64), FRONT / "public/icon_32x32@2x.png")
    salvar(ladrilho(256), FRONT / "public/logo-collapsed.png")

    if shutil.which("iconutil"):
        with tempfile.TemporaryDirectory() as pasta:
            conjunto = Path(pasta) / "icon.iconset"
            conjunto.mkdir()
            for t in (16, 32, 128, 256, 512):
                salvar(ladrilho(t, True), conjunto / f"icon_{t}x{t}.png")
                salvar(ladrilho(2 * t, True), conjunto / f"icon_{t}x{t}@2x.png")
            subprocess.run(["iconutil", "-c", "icns", conjunto, "-o", AQUI / "icon.icns"], check=True)
        shutil.copyfile(AQUI / "icon.icns", AQUI / "app_icon.icns")
    else:
        print("iconutil não encontrado: o .icns não foi refeito")
    print("ícones gerados")


if __name__ == "__main__":
    main()
