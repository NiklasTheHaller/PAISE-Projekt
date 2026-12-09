use std::{fs, path::Path, process::ExitCode};

use lopdf::{
    Document, Object, Stream, StringFormat,
    content::{Content, Operation},
    dictionary,
};

fn main() -> ExitCode {
    let out_dir = Path::new("examples");
    if let Err(err) = fs::create_dir_all(out_dir) {
        eprintln!("failed to create examples directory: {err}");
        return ExitCode::FAILURE;
    }

    let samples: [(&str, &[&str]); 3] = [
        (
            "rechnung.pdf",
            &[
                "Acme Cloud Services GmbH",
                "Rechnung",
                "Kundennummer: KD-99881",
                "Rechnungsnummer: RE-2026-9812",
                "Rechnungsdatum: 14.10.2026",
                "Pos Beschreibung Menge Einzelpreis Gesamt",
                "1 Server Hosting Q4 1 Stk 1.000,00 EUR 1.000,00 EUR",
                "Zwischensumme: 1.000,00 EUR",
                "MwSt. 19%: 190,00 EUR",
                "Gesamtbetrag: 1.190,00 EUR",
            ],
        ),
        (
            "zertifikat.pdf",
            &[
                "Teilnahmezertifikat",
                "Recipient: Max Mustermann",
                "Course Name: AI-Driven Software Engineering",
                "Grade: 1.3",
                "Date: 2026-11-20",
            ],
        ),
        ("scan_leer.pdf", &[]),
    ];

    for (filename, lines) in samples {
        let path = out_dir.join(filename);
        let pdf_bytes = build_pdf(lines);
        if let Err(err) = fs::write(&path, pdf_bytes) {
            eprintln!("failed to write {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
        println!("generated {}", path.display());
    }

    ExitCode::SUCCESS
}

fn build_pdf(lines: &[&str]) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });

    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_id,
        },
    });

    let mut ops = Vec::new();
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new("Tf", vec!["F1".into(), 11.into()]));
    ops.push(Operation::new("Td", vec![50.into(), 760.into()]));
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            ops.push(Operation::new("Td", vec![0.into(), (-16).into()]));
        }
        ops.push(Operation::new(
            "Tj",
            vec![Object::String(encode_win_ansi(line), StringFormat::Literal)],
        ));
    }
    ops.push(Operation::new("ET", vec![]));

    let content = Content { operations: ops };
    let content_bytes = content.encode().unwrap_or_default();
    let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));

    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Resources" => resources_id,
        "Contents" => content_id,
    });

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(page_id)],
            "Count" => 1,
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let mut buf = Vec::new();
    let _ = doc.save_to(&mut buf);
    buf
}

fn encode_win_ansi(input: &str) -> Vec<u8> {
    input
        .chars()
        .map(|ch| match ch {
            '€' => 0x80,
            'Ä' => 0xC4,
            'Ö' => 0xD6,
            'Ü' => 0xDC,
            'ß' => 0xDF,
            'ä' => 0xE4,
            'ö' => 0xF6,
            'ü' => 0xFC,
            c if c.is_ascii() => c as u8,
            _ => b'?',
        })
        .collect()
}
