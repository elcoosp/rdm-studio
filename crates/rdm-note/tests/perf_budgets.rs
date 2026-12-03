//! M20.27 — note-generation performance budgets (§3): a 200-member note
//! renders in ≤ 4 s (.docx) and ≤ 6 s (PDF/A). Asserted only in release
//! builds (like the pushover budget); debug runs stay informational.

use std::time::Instant;

use rdm_note::cartouche::Cartouche;
use rdm_note::chapters::ChapterId;
use rdm_note::i18n::NoteLocale;
use rdm_note::model::{Block, Cell, ChapterContent, NoteDocument, PackListing};
use rdm_note::{docx, pdf};

/// Builds a 200-member verification note (table of 200 rows).
fn note_200_members() -> NoteDocument {
    let rows: Vec<Vec<Cell>> = (1..=200)
        .map(|index| {
            let eta = 0.35 + f64::from(index % 60) * 0.009;
            vec![
                Cell::text(format!("B{index}")),
                Cell::traced(
                    format!("{},{}", eta, index % 10),
                    eta,
                    "-",
                    format!("etas/member/{index}/flexion"),
                ),
                Cell::traced(
                    format!("{},{}", eta * 0.8, index % 10),
                    eta * 0.8,
                    "-",
                    format!("etas/member/{index}/flambement"),
                ),
                Cell::text("Vérifié"),
            ]
        })
        .collect();
    NoteDocument {
        locale: NoteLocale::Fr,
        cartouche: Cartouche {
            projet: "Bench — 200 barres".to_owned(),
            bet: "BET Bench".to_owned(),
            reference: "BENCH-200".to_owned(),
            indice: "A".to_owned(),
            date: "2026-12-01".to_owned(),
            ..Cartouche::default()
        },
        chapters: vec![
            ChapterContent {
                id: ChapterId::NormesPacks,
                blocks: Vec::new(),
            },
            ChapterContent {
                id: ChapterId::VerificationsEluEls,
                blocks: vec![Block::Table {
                    caption: "Vérifications ELU — 200 barres".to_owned(),
                    header: vec![
                        "Barre".to_owned(),
                        "η flex".to_owned(),
                        "η flamb".to_owned(),
                        "Verdict".to_owned(),
                    ],
                    rows,
                    repeat_header: true,
                }],
            },
            ChapterContent {
                id: ChapterId::AnnexeTrace,
                blocks: Vec::new(),
            },
        ],
        model_hash: "bench-hash-200".to_owned(),
        repro_stamp: "v3.1.0|bench-hash-200".to_owned(),
        packs: vec![PackListing {
            pack: "EN 1993-1-1".to_owned(),
            version: "2005".to_owned(),
            draft: false,
            hash: None,
        }],
        indice: "A".to_owned(),
        evolutions: Vec::new(),
    }
}

/// M20.27: .docx ≤ 4 s for the 200-member note (release only).
// oracle: report-render performance budget invariant (internal contract, no external fixture)
#[test]
fn docx_200_members_within_4s() {
    let document = note_200_members();
    let start = Instant::now();
    let bytes = docx::render_docx(&document).expect("docx renders");
    let elapsed = start.elapsed();
    assert_ne!(bytes, [] as [u8; 0]);
    if cfg!(debug_assertions) {
        println!("docx 200-member note (debug): {elapsed:.2?} — budget asserted in release only");
    } else {
        assert!(
            elapsed.as_secs_f64() <= 4.0,
            "docx budget exceeded: {elapsed:.2?} > 4 s"
        );
    }
}

/// M20.27: PDF/A ≤ 6 s for the 200-member note (release only).
// oracle: report-render performance budget invariant (internal contract, no external fixture)
#[test]
fn pdf_200_members_within_6s() {
    let document = note_200_members();
    let start = Instant::now();
    let bytes = pdf::render_pdf(&document).expect("pdf renders");
    let elapsed = start.elapsed();
    assert_ne!(bytes, [] as [u8; 0]);
    if cfg!(debug_assertions) {
        println!("pdf 200-member note (debug): {elapsed:.2?} — budget asserted in release only");
    } else {
        assert!(
            elapsed.as_secs_f64() <= 6.0,
            "pdf budget exceeded: {elapsed:.2?} > 6 s"
        );
    }
}
