"""Zero-dependency pure-Python PDF certificate generator with verification QR/URL."""

import hashlib


def _pdf_escape(text: str) -> str:
    return text.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")


def _qr_grid_ops(seed_text: str, x0: float, y0: float, size: float = 72.0) -> list[str]:
    """Generate a deterministic 21x21 verification visual matrix in PDF path ops."""
    digest = hashlib.sha256(seed_text.encode("utf-8")).digest()
    n = 21
    cell = size / n
    ops = ["0.05 0.12 0.18 rg"]
    for r in range(n):
        for c in range(n):
            in_tl = r < 7 and c < 7
            in_tr = r < 7 and c >= n - 7
            in_bl = r >= n - 7 and c < 7
            if in_tl or in_tr or in_bl:
                lr = r if r < 7 else r - (n - 7)
                lc = c if c < 7 else c - (n - 7)
                filled = (
                    lr in (0, 6)
                    or lc in (0, 6)
                    or (2 <= lr <= 4 and 2 <= lc <= 4)
                )
            else:
                bit_idx = (r * n + c) % (len(digest) * 8)
                filled = bool((digest[bit_idx // 8] >> (bit_idx % 8)) & 1)
            if filled:
                px = x0 + c * cell
                py = y0 + (n - 1 - r) * cell
                ops.append(f"{px:.2f} {py:.2f} {cell:.2f} {cell:.2f} re f")
    return ops


def render_certificate_pdf(
    *,
    uid: str,
    recipient: str,
    institution: str,
    cert_type: str,
    achievement: str,
    issued_at: str,
    verification_tier: str,
    verify_url: str,
) -> bytes:
    """Render a valid single-page Landscape Letter PDF certificate."""
    w, h = 792, 612
    lines = [
        # Dark midnight background
        "0.035 0.055 0.086 rg",
        f"0 0 {w} {h} re f",
        # Outer cyan border
        "0.24 0.88 0.93 RG",
        "2 w",
        f"28 28 {w - 56} {h - 56} re S",
        # Inner subtle border
        "0.15 0.25 0.35 RG",
        "0.8 w",
        f"38 38 {w - 76} {h - 76} re S",
        # Header badge
        "0.24 0.88 0.93 rg",
        "BT /F2 12 Tf 64 535 Td (DROIDLAB ANDROID SECURITY ACADEMY & CTF) Tj ET",
        "0.95 0.97 0.99 rg",
        "BT /F2 28 Tf 64 490 Td (CERTIFICATE OF ACHIEVEMENT) Tj ET",
        # Type & tier
        "0.31 0.91 0.72 rg",
        f"BT /F1 13 Tf 64 456 Td ({_pdf_escape(cert_type.upper())}  |  {_pdf_escape(verification_tier.upper())}) Tj ET",
        # Recipient
        "0.62 0.69 0.76 rg",
        "BT /F1 12 Tf 64 405 Td (PRESENTED TO) Tj ET",
        "0.95 0.97 0.99 rg",
        f"BT /F2 26 Tf 64 370 Td ({_pdf_escape(recipient)}) Tj ET",
        # Achievement
        "0.62 0.69 0.76 rg",
        "BT /F1 12 Tf 64 322 Td (FOR COMPLETING / ACHIEVING) Tj ET",
        "0.24 0.88 0.93 rg",
        f"BT /F2 18 Tf 64 292 Td ({_pdf_escape(achievement)}) Tj ET",
        # Metadata
        "0.85 0.90 0.95 rg",
        f"BT /F1 11 Tf 64 230 Td (Institution: {_pdf_escape(institution or 'DroidLab Open Academy')}) Tj ET",
        f"BT /F1 11 Tf 64 210 Td (Issued (UTC): {_pdf_escape(issued_at)}) Tj ET",
        f"BT /F1 10 Tf 64 190 Td (Certificate ID: {_pdf_escape(uid)}) Tj ET",
        f"BT /F1 9 Tf 64 170 Td (Verify: {_pdf_escape(verify_url)}) Tj ET",
        # White box for QR
        "0.98 0.99 1.0 rg",
        "620 72 88 88 re f",
        *_qr_grid_ops(f"{uid}|{verify_url}", 628, 80, 72.0),
        "0.62 0.69 0.76 rg",
        "BT /F1 8 Tf 620 58 Td (SCAN / VERIFY ID) Tj ET",
    ]
    stream = "\n".join(lines).encode("latin-1", errors="replace")

    objs = [
        b"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n",
        b"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n",
        f"3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >> endobj\n".encode("ascii"),
        b"4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n",
        b"5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >> endobj\n",
        f"6 0 obj << /Length {len(stream)} >> stream\n".encode("ascii")
        + stream
        + b"\nendstream endobj\n",
    ]

    pdf = bytearray(b"%PDF-1.4\n")
    offsets = [0]
    for obj in objs:
        offsets.append(len(pdf))
        pdf.extend(obj)
    xref_pos = len(pdf)
    pdf.extend(f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode("ascii"))
    for off in offsets[1:]:
        pdf.extend(f"{off:010d} 00000 n \n".encode("ascii"))
    pdf.extend(
        f"trailer << /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n".encode("ascii")
    )
    return bytes(pdf)
