//! Renders the golden sample note (docx + pdf) to /tmp for structural
//! verification (LibreOffice round-trip in CI and local checks).

use rdm_note::cartouche::Cartouche;
use rdm_note::chapters::ChapterId;
use rdm_note::i18n::NoteLocale;
use rdm_note::model::{Block, Cell, ChapterContent, Figure, NoteDocument, PackListing};
use rdm_note::{docx, pdf};
use rdm_trace::Math;

fn document() -> NoteDocument {
    // 1×1 white PNG (IHDR + minimal IDAT via stored deflate).
    let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend_from_slice(&13u32.to_be_bytes());
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&160u32.to_be_bytes());
    png.extend_from_slice(&100u32.to_be_bytes());
    png.extend_from_slice(&[8, 2, 0, 0, 0]);
    let scanline = vec![0u8; 1 + 160 * 3 * 100];
    let mut zlib = vec![0x78, 0x01];
    // stored deflate blocks of ≤ 65535 bytes each
    let chunks: Vec<&[u8]> = scanline.chunks(65_535).collect();
    for (index, chunk) in chunks.iter().enumerate() {
        let last = index + 1 == chunks.len();
        zlib.push(u8::from(last));
        zlib.extend_from_slice(&(chunk.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(chunk.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    if chunks.is_empty() {
        zlib.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
    }
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in &scanline {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    png.extend_from_slice(&(zlib.len() as u32).to_be_bytes());
    png.extend_from_slice(b"IDAT");
    png.extend_from_slice(&zlib);
    png.extend_from_slice(&0u32.to_be_bytes());
    png.extend_from_slice(b"IEND");
    png.extend_from_slice(&0u32.to_be_bytes());

    NoteDocument {
        locale: NoteLocale::Fr,
        cartouche: Cartouche {
            projet: "Halle de stockage — Vérification charpente".to_owned(),
            moa: "Commune de Valmont".to_owned(),
            moe: "Atelier d'Architecture Valmont".to_owned(),
            bet: "BET Structures & Métal".to_owned(),
            redacteur: "L. Martin".to_owned(),
            verificateur: "A. Diallo".to_owned(),
            indice: "B".to_owned(),
            date: "2026-12-01".to_owned(),
            reference: "BET-2026-0142-NA".to_owned(),
            logo_png: None,
            adresse: "12 rue de la Charpente, 69007 Lyon".to_owned(),
        },
        chapters: vec![
            ChapterContent { id: ChapterId::NormesPacks, blocks: Vec::new() },
            ChapterContent {
                id: ChapterId::VerificationsEluEls,
                blocks: vec![
                    Block::Heading { text: "Flexion — poutre B2".to_owned() },
                    Block::Formula {
                        ast: Math::div(
                            Math::mul(Math::sym("W_pl,y"), Math::sym("f_y")),
                            Math::sym("γ_M0"),
                        ),
                        substituted: "486,0e3 mm³ · 235,0 MPa / 1,00 = 114,2 kN·m".to_owned(),
                        trace_id: Some("member1/mcryd-formula".to_owned()),
                    },
                    Block::Table {
                        caption: "Vérifications ELU — barres courantes".to_owned(),
                        header: vec![
                            "Barre".to_owned(),
                            "η flex".to_owned(),
                            "η flamb".to_owned(),
                            "Verdict".to_owned(),
                        ],
                        rows: (1..=40)
                            .map(|index| {
                                let eta = 0.42 + f64::from(index) * 0.011;
                                vec![
                                    Cell::text(format!("B{index}")),
                                    Cell::traced(
                                        format!("{},{}", eta, 87 % 10),
                                        eta,
                                        "-",
                                        format!("etas/member/{index}/flexion"),
                                    ),
                                    Cell::traced(
                                        format!("{},{}", eta * 0.8, 42 % 10),
                                        eta * 0.8,
                                        "-",
                                        format!("etas/member/{index}/flambement"),
                                    ),
                                    Cell::text("Vérifié"),
                                ]
                            })
                            .collect(),
                        repeat_header: true,
                    },
                    Block::Figure {
                        figure: Figure {
                            png,
                            caption: "Déformée ELU 1 (échelle 50)".to_owned(),
                            alt_text:
                                "Courbe de déformée de la poutre B2 sous la combinaison ELU 1"
                                    .to_owned(),
                            width_mm: 150.0,
                        },
                    },
                    Block::FreeText {
                        text: "Observation du vérificateur : contrôle visuel des soudures de pied de poteau recommandé avant visa."
                            .to_owned(),
                    },
                ],
            },
            ChapterContent { id: ChapterId::AnnexeTrace, blocks: Vec::new() },
        ],
        model_hash: "9f2c1a7b4e8d5f0c1a2b3c4d5e6f7081".to_owned(),
        repro_stamp: "v3.1.0|packs:ec3:en1990|9f2c1a7b4e8d5f0c1a2b3c4d5e6f7081".to_owned(),
        packs: vec![
            PackListing { pack: "EN 1990".to_owned(), version: "2002".to_owned(), draft: false, hash: None },
            PackListing { pack: "EN 1993-1-1".to_owned(), version: "2005".to_owned(), draft: false, hash: None },
            PackListing { pack: "EN 1993-1-8/NA".to_owned(), version: "NA 2014".to_owned(), draft: true, hash: None },
        ],
        indice: "B".to_owned(),
        evolutions: Vec::new(),
    }
}

fn main() {
    let doc = document();
    let docx_bytes = docx::render_docx(&doc).expect("docx renders");
    std::fs::write("/tmp/note-sample.docx", &docx_bytes).expect("docx written");
    let pdf_bytes = pdf::render_pdf(&doc).expect("pdf renders");
    std::fs::write("/tmp/note-sample.pdf", &pdf_bytes).expect("pdf written");
    println!(
        "docx {} bytes, pdf {} bytes — written to /tmp/note-sample.{{docx,pdf}}",
        docx_bytes.len(),
        pdf_bytes.len()
    );
    // Sanity: verify note round-trip.
    assert!(
        rdm_note::integrity::verify_note(&docx_bytes, "9f2c1a7b4e8d5f0c1a2b3c4d5e6f7081").unwrap()
    );
    assert!(
        rdm_note::integrity::verify_note(&pdf_bytes, "9f2c1a7b4e8d5f0c1a2b3c4d5e6f7081").unwrap()
    );
}
