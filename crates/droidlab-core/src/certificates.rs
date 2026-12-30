use sha2::{Digest, Sha256};

fn pdf_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}

fn qr_grid_ops(seed_text: &str, x0: f64, y0: f64, size: f64) -> Vec<String> {
    let mut hasher = Sha256::new();
    hasher.update(seed_text.as_bytes());
    let digest = hasher.finalize();
    let n = 21usize;
    let cell = size / (n as f64);
    let mut ops = vec!["0.05 0.12 0.18 rg".to_string()];

    for r in 0..n {
        for c in 0..n {
            let in_tl = r < 7 && c < 7;
            let in_tr = r < 7 && c >= n - 7;
            let in_bl = r >= n - 7 && c < 7;
            let filled = if in_tl || in_tr || in_bl {
                let lr = if r < 7 { r } else { r - (n - 7) };
                let lc = if c < 7 { c } else { c - (n - 7) };
                lr == 0 || lr == 6 || lc == 0 || lc == 6 || ((2..=4).contains(&lr) && (2..=4).contains(&lc))
            } else {
                let bit_idx = (r * n + c) % (digest.len() * 8);
                ((digest[bit_idx / 8] >> (bit_idx % 8)) & 1) == 1
            };
            if filled {
                let px = x0 + (c as f64) * cell;
                let py = y0 + ((n - 1 - r) as f64) * cell;
                ops.push(format!("{px:.2} {py:.2} {cell:.2} {cell:.2} re f"));
            }
        }
    }
    ops
}

pub fn render_certificate_pdf(
    uid: &str,
    recipient: &str,
    institution: &str,
    cert_type: &str,
    achievement: &str,
    issued_at: &str,
    verification_tier: &str,
    verify_url: &str,
) -> Vec<u8> {
    let w = 792;
    let h = 612;
    let inst_label = if institution.is_empty() {
        "DroidLab Open Academy"
    } else {
        institution
    };

    let mut lines = vec![
        "0.035 0.055 0.086 rg".to_string(),
        format!("0 0 {w} {h} re f"),
        "0.24 0.88 0.93 RG".to_string(),
        "2 w".to_string(),
        format!("28 28 {} {} re S", w - 56, h - 56),
        "0.15 0.25 0.35 RG".to_string(),
        "0.8 w".to_string(),
        format!("38 38 {} {} re S", w - 76, h - 76),
        "0.24 0.88 0.93 rg".to_string(),
        "BT /F2 12 Tf 64 535 Td (DROIDLAB ANDROID SECURITY ACADEMY & CTF) Tj ET".to_string(),
        "0.95 0.97 0.99 rg".to_string(),
        "BT /F2 28 Tf 64 490 Td (CERTIFICATE OF ACHIEVEMENT) Tj ET".to_string(),
        "0.31 0.91 0.72 rg".to_string(),
        format!(
            "BT /F1 13 Tf 64 456 Td ({}  |  {}) Tj ET",
            pdf_escape(&cert_type.to_uppercase()),
            pdf_escape(&verification_tier.to_uppercase())
        ),
        "0.62 0.69 0.76 rg".to_string(),
        "BT /F1 12 Tf 64 405 Td (PRESENTED TO) Tj ET".to_string(),
        "0.95 0.97 0.99 rg".to_string(),
        format!(
            "BT /F2 26 Tf 64 370 Td ({}) Tj ET",
            pdf_escape(recipient)
        ),
        "0.62 0.69 0.76 rg".to_string(),
        "BT /F1 12 Tf 64 322 Td (FOR COMPLETING / ACHIEVING) Tj ET".to_string(),
        "0.24 0.88 0.93 rg".to_string(),
        format!(
            "BT /F2 18 Tf 64 292 Td ({}) Tj ET",
            pdf_escape(achievement)
        ),
        "0.85 0.90 0.95 rg".to_string(),
        format!(
            "BT /F1 11 Tf 64 230 Td (Institution: {}) Tj ET",
            pdf_escape(inst_label)
        ),
        format!(
            "BT /F1 11 Tf 64 210 Td (Issued (UTC): {}) Tj ET",
            pdf_escape(issued_at)
        ),
        format!(
            "BT /F1 10 Tf 64 190 Td (Certificate ID: {}) Tj ET",
            pdf_escape(uid)
        ),
        format!(
            "BT /F1 9 Tf 64 170 Td (Verify: {}) Tj ET",
            pdf_escape(verify_url)
        ),
        "0.98 0.99 1.0 rg".to_string(),
        "620 72 88 88 re f".to_string(),
    ];
    lines.extend(qr_grid_ops(&format!("{uid}|{verify_url}"), 628.0, 80.0, 72.0));
    lines.push("0.62 0.69 0.76 rg".to_string());
    lines.push("BT /F1 8 Tf 620 58 Td (SCAN / VERIFY ID) Tj ET".to_string());

    let stream = lines.join("\n").into_bytes();
    let objs: Vec<Vec<u8>> = vec![
        b"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n".to_vec(),
        b"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n".to_vec(),
        format!("3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >> endobj\n").into_bytes(),
        b"4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n".to_vec(),
        b"5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >> endobj\n".to_vec(),
        [
            format!("6 0 obj << /Length {} >> stream\n", stream.len()).into_bytes(),
            stream,
            b"\nendstream endobj\n".to_vec(),
        ].concat(),
    ];

    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0usize];
    for obj in &objs {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj);
    }
    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in &offsets[1..] {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer << /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_pdf_header_and_eof() {
        let bytes = render_certificate_pdf(
            "1234-5678",
            "Alice",
            "Example Univ",
            "First place",
            "Autumn CTF",
            "2026-12-30T00:00:00Z",
            "server_verified",
            "/ctf/verify/1234-5678",
        );
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(bytes.ends_with(b"%%EOF\n"));
    }
}
